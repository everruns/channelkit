//! GitHub issue/PR comments. The host owns webhook acknowledgement and installation tokens.
use channelkit::{
    http::{
        SharedTransport,
        provider::{self, Authorization, JsonClient, TokenProvider},
    },
    *,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Scoped to one repository; construct separate adapters for separately authorized installs.
#[derive(Clone)]
pub struct GitHub {
    installation: String,
    repository: String,
    owner: String,
    repo: String,
    secret: String,
    bot: String,
    app_installation: Option<u64>,
    client: JsonClient,
}
#[derive(Clone)]
enum Thread {
    Issue(String),
    Review { pull: String, root: String },
}
impl GitHub {
    pub fn new(
        installation: impl Into<String>,
        repository: impl Into<String>,
        token: impl Into<String>,
        secret: impl Into<String>,
        bot_username: impl Into<String>,
    ) -> Result<Self> {
        let repository = repository.into();
        let (owner, repo) = repository
            .split_once('/')
            .ok_or(Error::InvalidInput("GitHub repository"))?;
        for part in [owner, repo] {
            if part.is_empty()
                || part.len() > 100
                || !part
                    .bytes()
                    .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_' | b'.'))
                || matches!(part, "." | "..")
            {
                return Err(Error::InvalidInput("GitHub repository"));
            }
        }
        let adapter = Self {
            installation: installation.into(),
            owner: owner.into(),
            repo: repo.into(),
            repository,
            secret: secret.into(),
            bot: bot_username.into(),
            app_installation: None,
            client: JsonClient::new("https://api.github.com", token, Authorization::Bearer)?
                .header("x-github-api-version", "2026-03-10"),
        };
        provider::validate_secret(&adapter.secret)?;
        provider::validate_secret(&adapter.bot)?;
        adapter.key(None)?;
        Ok(adapter)
    }
    pub fn from_env(installation: impl Into<String>) -> Result<Self> {
        let read = |key| std::env::var(key).map_err(|_| Error::InvalidInput(key));
        Self::new(
            installation,
            read("GITHUB_REPOSITORY")?,
            read("GITHUB_TOKEN")?,
            read("GITHUB_WEBHOOK_SECRET")?,
            read("GITHUB_BOT_USERNAME")?,
        )
    }
    pub fn transport(mut self, transport: SharedTransport) -> Self {
        self.client = self.client.transport(transport);
        self
    }
    pub fn api_origin(mut self, origin: &str) -> Result<Self> {
        self.client = self.client.api_origin(origin)?;
        Ok(self)
    }
    pub fn token_provider(mut self, token: Arc<dyn TokenProvider>) -> Self {
        self.client = self.client.token_provider(token);
        self
    }
    pub fn app_installation(mut self, id: u64) -> Self {
        self.app_installation = Some(id);
        self
    }
    fn key(&self, thread: Option<String>) -> Result<ConversationKey> {
        ConversationKey::new(
            Provider::Github,
            &self.installation,
            &self.repository,
            thread,
        )
    }
    fn thread(&self, key: &ConversationKey) -> Result<Thread> {
        self.check_scope(key)?;
        if key.channel != self.repository {
            return Err(Error::Scope);
        }
        let parts = key
            .thread
            .as_deref()
            .unwrap_or_default()
            .split(':')
            .collect::<Vec<_>>();
        match parts.as_slice() {
            ["issue", number] => {
                provider::decimal(number)?;
                Ok(Thread::Issue((*number).into()))
            }
            ["review", pull, root] => {
                provider::decimal(pull)?;
                provider::decimal(root)?;
                Ok(Thread::Review {
                    pull: (*pull).into(),
                    root: (*root).into(),
                })
            }
            _ => Err(Error::InvalidInput("GitHub thread")),
        }
    }
    fn message(&self, comment: &Value, key: ConversationKey) -> Result<Message> {
        let user = &comment["user"];
        let username = provider::required(user, "login")?;
        Ok(Message {
            reference: MessageRef {
                conversation: key.clone(),
                id: format!(
                    "{}:{}",
                    if matches!(self.thread(&key)?, Thread::Issue(_)) {
                        "comment"
                    } else {
                        "review"
                    },
                    provider::identifier(&comment["id"])?
                ),
            },
            author: User {
                id: provider::identifier(&user["id"])?,
                display_name: Some(username.into()),
                is_bot: user["type"] == "Bot" || username.eq_ignore_ascii_case(&self.bot),
            },
            text: comment["body"].as_str().unwrap_or_default().into(),
            attachments: vec![],
            direct: false,
            mentioned: mentions(comment["body"].as_str().unwrap_or_default(), &self.bot),
            reply_to: comment["in_reply_to_id"]
                .as_u64()
                .map(|v| format!("review:{v}")),
            timestamp: None,
        })
    }
    async fn comment_path(&self, target: &MessageRef) -> Result<Vec<String>> {
        let thread = self.thread(&target.conversation)?;
        let (namespace, id) = target
            .id
            .split_once(':')
            .ok_or(Error::InvalidInput("GitHub comment identifier"))?;
        provider::decimal(id)?;
        if namespace
            != match &thread {
                Thread::Issue(_) => "comment",
                Thread::Review { .. } => "review",
            }
        {
            return Err(Error::Scope);
        }
        let kind = match &thread {
            Thread::Issue(_) => "issues",
            Thread::Review { .. } => "pulls",
        };
        let path = vec![
            "repos".into(),
            self.owner.clone(),
            self.repo.clone(),
            kind.into(),
            "comments".into(),
            id.into(),
        ];
        let refs = path.iter().map(String::as_str).collect::<Vec<_>>();
        let comment = self
            .client
            .call("GET", &refs, &[], None, false)
            .await?
            .value;
        let suffix = match thread {
            Thread::Issue(number) => format!("/issues/{number}"),
            Thread::Review { pull, root } => {
                let root_matches = provider::identifier(&comment["id"]).ok().as_deref()
                    == Some(root.as_str())
                    || provider::identifier(&comment["in_reply_to_id"])
                        .ok()
                        .as_deref()
                        == Some(root.as_str());
                if !root_matches {
                    return Err(Error::Scope);
                }
                format!("/pulls/{pull}")
            }
        };
        let url = comment["issue_url"]
            .as_str()
            .or_else(|| comment["pull_request_url"].as_str())
            .ok_or(Error::InvalidResponse)?;
        if !url.ends_with(&suffix) {
            return Err(Error::Scope);
        }
        Ok(path)
    }
    pub async fn remove_reaction(&self, target: &MessageRef, reaction_id: &str) -> Result<()> {
        provider::decimal(reaction_id)?;
        let mut path = self.comment_path(target).await?;
        path.extend(["reactions".into(), reaction_id.into()]);
        self.client
            .call(
                "DELETE",
                &path.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
}
fn mentions(text: &str, name: &str) -> bool {
    let name = name.strip_suffix("[bot]").unwrap_or(name);
    text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '@' | '-' | '_'))
        .any(|word| {
            word.strip_prefix('@')
                .is_some_and(|v| v.eq_ignore_ascii_case(name))
        })
}
#[async_trait]
impl Adapter for GitHub {
    fn provider(&self) -> Provider {
        Provider::Github
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Conditional,
            edit: Support::Native,
            delete: Support::Native,
            history: Support::Native,
            streaming: Support::Emulated,
            typing: Support::Unsupported,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        provider::verify_hmac_hex(request, "x-hub-signature-256", &self.secret, "sha256=")?;
        let body = provider::json_webhook(request)?;
        if !body["repository"]["full_name"]
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case(&self.repository))
        {
            return Err(Error::Scope);
        }
        if self
            .app_installation
            .is_some_and(|id| body["installation"]["id"].as_u64() != Some(id))
        {
            return Err(Error::Scope);
        }
        let event = request
            .header_value("x-github-event")
            .ok_or(Error::InvalidInput("GitHub event header"))?;
        let action = body["action"].as_str().unwrap_or_default();
        let key = match event {
            "issue_comment" => Some(self.key(Some(format!(
                "issue:{}",
                provider::identifier(&body["issue"]["number"])?
            )))?),
            "pull_request_review_comment" => {
                let pull = provider::identifier(&body["pull_request"]["number"])?;
                let root = provider::identifier(
                    body["comment"]
                        .get("in_reply_to_id")
                        .filter(|v| !v.is_null())
                        .unwrap_or(&body["comment"]["id"]),
                )?;
                Some(self.key(Some(format!("review:{pull}:{root}")))?)
            }
            _ => None,
        };
        let mut events = vec![];
        if let Some(key) = key {
            let reference = MessageRef {
                conversation: key.clone(),
                id: format!(
                    "{}:{}",
                    if event == "issue_comment" {
                        "comment"
                    } else {
                        "review"
                    },
                    provider::identifier(&body["comment"]["id"])?
                ),
            };
            let kind = if action == "deleted" {
                Some(EventKind::Deleted(reference))
            } else if matches!(action, "created" | "edited") {
                let message = self.message(&body["comment"], key)?;
                if message.author.is_bot {
                    None
                } else if action == "edited" {
                    Some(EventKind::Updated(message))
                } else {
                    Some(EventKind::Message(message))
                }
            } else {
                None
            };
            if let Some(kind) = kind {
                // GitHub's delivery header is not covered by its body HMAC.
                events.push(Event {
                    id: format!("github:{}", hex::encode(Sha256::digest(&request.body))),
                    kind,
                });
            }
        }
        Ok(Ingress {
            response: WebhookResponse::json(json!({})),
            events,
        })
    }
    async fn post(&self, target: &ConversationKey, content: Content) -> Result<Receipt> {
        let text = provider::text(content)?;
        if text.len() > 65536 {
            return Err(Error::InvalidInput("GitHub comment length"));
        }
        let path = match self.thread(target)? {
            Thread::Issue(number) => vec![
                "repos".into(),
                self.owner.clone(),
                self.repo.clone(),
                "issues".into(),
                number,
                "comments".into(),
            ],
            Thread::Review { pull, root } => vec![
                "repos".into(),
                self.owner.clone(),
                self.repo.clone(),
                "pulls".into(),
                pull,
                "comments".into(),
                root,
                "replies".into(),
            ],
        };
        let response = self
            .client
            .call(
                "POST",
                &path.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                Some(json!({"body":text})),
                true,
            )
            .await?;
        let mut receipt = provider::receipt(target, &response.value["id"])?;
        receipt.messages[0].id = format!(
            "{}:{}",
            if matches!(self.thread(target)?, Thread::Issue(_)) {
                "comment"
            } else {
                "review"
            },
            receipt.messages[0].id
        );
        Ok(receipt)
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        let emoji = match emoji.ok_or(Error::Unsupported("remove GitHub reaction by its ID"))? {
            "👍" | "thumbsup" | "+1" => "+1",
            "👎" | "thumbsdown" | "-1" => "-1",
            "❤️" | "❤" | "heart" => "heart",
            value if ["laugh", "confused", "hooray", "rocket", "eyes"].contains(&value) => value,
            _ => return Err(Error::Unsupported("GitHub reaction")),
        };
        let mut path = self.comment_path(target).await?;
        path.push("reactions".into());
        self.client
            .call(
                "POST",
                &path.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                Some(json!({"content":emoji})),
                true,
            )
            .await?;
        Ok(())
    }
    async fn edit(&self, target: &MessageRef, content: Content) -> Result<()> {
        let text = provider::text(content)?;
        if text.len() > 65536 {
            return Err(Error::InvalidInput("GitHub comment length"));
        }
        let path = self.comment_path(target).await?;
        self.client
            .call(
                "PATCH",
                &path.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                Some(json!({"body":text})),
                true,
            )
            .await?;
        Ok(())
    }
    async fn delete(&self, target: &MessageRef) -> Result<()> {
        let path = self.comment_path(target).await?;
        self.client
            .call(
                "DELETE",
                &path.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
    async fn history(
        &self,
        target: &ConversationKey,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<HistoryPage> {
        let thread = self.thread(target)?;
        let (page, limit) = provider::page(cursor, limit)?;
        let (kind, number) = match &thread {
            Thread::Issue(number) => ("issues", number),
            Thread::Review { pull, .. } => ("pulls", pull),
        };
        let response = self
            .client
            .call(
                "GET",
                &["repos", &self.owner, &self.repo, kind, number, "comments"],
                &[("page", page.clone()), ("per_page", limit)],
                None,
                false,
            )
            .await?;
        let rows = response.value.as_array().ok_or(Error::InvalidResponse)?;
        let mut messages = vec![];
        for row in rows {
            if let Thread::Review { root, .. } = &thread
                && provider::identifier(&row["id"]).ok().as_deref() != Some(root.as_str())
                && provider::identifier(&row["in_reply_to_id"]).ok().as_deref()
                    != Some(root.as_str())
            {
                continue;
            }
            messages.push(self.message(row, target.clone())?);
        }
        let next_cursor = provider::next_page(&response.headers, &page);
        Ok(HistoryPage {
            messages,
            complete: next_cursor.is_none(),
            next_cursor,
            native: true,
        })
    }
}

#[doc = include_str!("../docs/github.md")]
pub mod guide {}
