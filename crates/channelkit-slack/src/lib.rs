//! Slack adapter: signed Events API/interactivity in, typed messaging operations out.
use channelkit::{
    http::{Request, ReqwestTransport, SharedTransport, validate_api_origin},
    *,
};
use futures_util::StreamExt;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

mod history;
pub use history::{SlackHistoryMessage, SlackHistoryPage};
mod identity;
pub use identity::{SlackIdentity, inspect_token};
mod media;
pub use media::{SlackUploadOptions, SlackUploadedFile};
mod streaming;
pub use streaming::StreamRecipient;
mod messages;
mod ui;
pub use messages::{
    MAX_MARKDOWN_CHARS, SlackButton, SlackCard, SlackMessageMetadata, SlackPostOptions,
    SlackResponseUrl, markdown_payloads,
};
pub use ui::ui_payloads;
mod ingress;
pub use ingress::{
    SlackAttachment, SlackEventContext, SlackFile, SlackIngress, SlackInteractionContext,
};

/// Maximum bytes returned by one authenticated Slack file download.
pub const MAX_DOWNLOAD_BYTES: usize = 25 * 1024 * 1024;

pub trait Clock: Send + Sync {
    fn now(&self) -> u64;
}
pub struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

/// No Debug implementation: app secrets and bot tokens stay outside diagnostics.
#[derive(Clone)]
pub struct Slack {
    installation: String,
    team: String,
    token: Option<String>,
    secret: Option<String>,
    api: String,
    transport: SharedTransport,
    clock: Arc<dyn Clock>,
    bot: Option<String>,
}
impl Slack {
    pub fn new(
        installation: impl Into<String>,
        team: impl Into<String>,
        token: impl Into<String>,
        signing_secret: impl Into<String>,
    ) -> Result<Self> {
        Self::configured(
            installation.into(),
            team.into(),
            Some(token.into()),
            Some(signing_secret.into()),
        )
    }
    /// Outbound operations and normalization for a host-authenticated Socket Mode
    /// connection. Signed HTTP ingress is explicitly disabled, not given a fake secret.
    pub fn new_socket_mode(
        installation: impl Into<String>,
        team: impl Into<String>,
        token: impl Into<String>,
    ) -> Result<Self> {
        Self::configured(installation.into(), team.into(), Some(token.into()), None)
    }
    /// Signed ingress before OAuth has supplied a bot token. Outbound methods
    /// fail before I/O; no dummy credential is constructed or transmitted.
    pub fn new_ingress(
        installation: impl Into<String>,
        team: impl Into<String>,
        signing_secret: impl Into<String>,
    ) -> Result<Self> {
        Self::configured(
            installation.into(),
            team.into(),
            None,
            Some(signing_secret.into()),
        )
    }

    fn token(&self) -> Result<&str> {
        self.token
            .as_deref()
            .ok_or(Error::Unsupported("Slack outbound credentials"))
    }

    fn configured(
        installation: String,
        team: String,
        token: Option<String>,
        secret: Option<String>,
    ) -> Result<Self> {
        let adapter = Self {
            installation,
            team,
            token,
            secret,
            api: "https://slack.com/api".into(),
            transport: Arc::new(ReqwestTransport::new()?),
            clock: Arc::new(SystemClock),
            bot: None,
        };
        if adapter.installation.len() > 256 || adapter.team.len() > 256 {
            return Err(Error::InvalidInput("Slack installation or team identifier"));
        }
        if [&adapter.installation, &adapter.team]
            .iter()
            .any(|v| v.is_empty() || v.len() > 4096)
            || adapter
                .token
                .as_ref()
                .is_some_and(|token| token.is_empty() || token.len() > 4096)
            || adapter
                .secret
                .as_ref()
                .is_some_and(|secret| secret.is_empty() || secret.len() > 4096)
        {
            return Err(Error::InvalidInput("Slack credentials and installation"));
        }
        Ok(adapter)
    }
    pub fn from_env(installation: &str) -> Result<Self> {
        let read = |key| std::env::var(key).map_err(|_| Error::InvalidInput(key));
        Self::new(
            installation,
            read("SLACK_TEAM_ID")?,
            read("SLACK_BOT_TOKEN")?,
            read("SLACK_SIGNING_SECRET")?,
        )
    }
    pub fn transport(mut self, transport: SharedTransport) -> Self {
        self.transport = transport;
        self
    }
    pub fn api_origin(mut self, origin: &str) -> Result<Self> {
        validate_api_origin(origin)?;
        self.api = origin.trim_end_matches('/').into();
        Ok(self)
    }
    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }
    pub fn bot_user(mut self, id: impl Into<String>) -> Self {
        self.bot = Some(id.into());
        self
    }
    fn verify(&self, request: &WebhookRequest) -> Result<()> {
        let secret = self
            .secret
            .as_deref()
            .ok_or(Error::Unsupported("Slack signed HTTP ingress"))?;
        verify_signature(secret, request, self.clock.now())
    }
    fn key(&self, channel: &str, thread: Option<String>) -> Result<ConversationKey> {
        ConversationKey::new(Provider::Slack, &self.installation, channel, thread)
    }
    fn user(value: &Value) -> Result<User> {
        let id = value
            .as_str()
            .or_else(|| value["id"].as_str())
            .filter(|v| !v.is_empty())
            .ok_or(Error::InvalidInput("Slack actor"))?;
        Ok(User {
            id: id.into(),
            display_name: None,
            is_bot: false,
        })
    }
    fn message(&self, event: &Value) -> Result<Option<Message>> {
        self.parse_message(event, true)
    }
    fn parse_message(&self, event: &Value, filter_bots: bool) -> Result<Option<Message>> {
        if (filter_bots && event.get("bot_id").is_some())
            || event["subtype"]
                .as_str()
                .is_some_and(|v| v != "file_share" && v != "thread_broadcast")
        {
            return Ok(None);
        }
        let channel = required(event, "channel")?;
        let ts = required(event, "ts")?;
        let thread = event["thread_ts"].as_str().unwrap_or(ts).to_owned();
        let text = event["text"].as_str().unwrap_or_default().to_owned();
        let attachments = event["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|file| {
                file["id"].as_str().map(|id| Attachment {
                    id: id.into(),
                    name: file["name"].as_str().map(str::to_owned),
                    media_type: file["mimetype"].as_str().map(str::to_owned),
                    size: file["size"].as_u64(),
                })
            })
            .collect::<Vec<_>>();
        if text.is_empty() && attachments.is_empty() && !ingress::has_display_attachments(event) {
            return Ok(None);
        }
        let mut author = Self::user(&event["user"])?;
        author.is_bot = event["bot_id"].is_string();
        if filter_bots && self.bot.as_deref() == Some(&author.id) {
            return Ok(None);
        }
        Ok(Some(Message {
            reference: MessageRef {
                conversation: self.key(channel, Some(thread))?,
                id: ts.into(),
            },
            author,
            text,
            attachments,
            direct: event["channel_type"] == "im" || channel.starts_with('D'),
            mentioned: event["type"] == "app_mention",
            reply_to: event["thread_ts"].as_str().map(str::to_owned),
            timestamp: ts.split('.').next().and_then(|t| t.parse().ok()),
        }))
    }
    fn decode(&self, value: Value) -> Result<Ingress> {
        let mut events = Vec::new();
        if value["type"] == "url_verification" {
            return Ok(Ingress {
                response: WebhookResponse::json(
                    json!({"challenge": required(&value,"challenge")?}),
                ),
                events,
            });
        }
        let team = value["team_id"]
            .as_str()
            .or_else(|| value["team"]["id"].as_str());
        if team != Some(&self.team) {
            return Err(Error::Scope);
        }
        if value["type"] == "block_actions" {
            let channel = value["channel"]["id"]
                .as_str()
                .or_else(|| value["container"]["channel_id"].as_str())
                .filter(|channel| !channel.is_empty())
                .ok_or(Error::InvalidInput("Slack action channel"))?;
            let message_id = value["message"]["ts"]
                .as_str()
                .or_else(|| value["container"]["message_ts"].as_str());
            let thread = value["message"]["thread_ts"]
                .as_str()
                .or_else(|| value["container"]["thread_ts"].as_str())
                .or(message_id)
                .map(str::to_owned);
            for action in value["actions"].as_array().into_iter().flatten() {
                let id = required(action, "action_id")?;
                let selection = action["value"]
                    .as_str()
                    .or_else(|| action["selected_option"]["value"].as_str())
                    .unwrap_or_default();
                let action_event = ActionEvent {
                    conversation: self.key(channel, thread.clone())?,
                    actor: Self::user(&value["user"])?,
                    id: id.into(),
                    value: if let Some(options) = action["selected_options"].as_array() {
                        json!(options.iter().map(|o| &o["value"]).collect::<Vec<_>>()).to_string()
                    } else {
                        selection.into()
                    },
                    message_id: message_id.map(str::to_owned),
                };
                let time = required(action, "action_ts")?;
                events.push(Event {
                    id: format!("action:{id}:{time}"),
                    kind: EventKind::Action(action_event),
                });
            }
            return Ok(Ingress {
                response: WebhookResponse::json(json!({})),
                events,
            });
        }
        if value.get("command").is_some() {
            let command = required(&value, "command")?;
            let actor = Self::user(&value["user_id"])?;
            events.push(Event {
                id: format!("command:{}", required(&value, "trigger_id")?),
                kind: EventKind::Command(CommandEvent {
                    conversation: self.key(required(&value, "channel_id")?, None)?,
                    actor,
                    command: command.into(),
                    text: value["text"].as_str().unwrap_or_default().into(),
                }),
            });
            return Ok(Ingress {
                response: WebhookResponse::json(json!({})),
                events,
            });
        }
        if value["type"] != "event_callback" {
            return Ok(Ingress {
                response: WebhookResponse::json(json!({"ok":true})),
                events,
            });
        }
        let event = &value["event"];
        match event["type"].as_str().unwrap_or_default() {
            "message" | "app_mention" => {
                if event["subtype"] == "message_changed" {
                    let mut changed = event["message"].clone();
                    changed
                        .as_object_mut()
                        .ok_or(Error::InvalidInput("Slack edited message"))?
                        .insert("channel".into(), event["channel"].clone());
                    if let Some(message) = self.message(&changed)? {
                        events.push(Event {
                            id: required(&value, "event_id")?.into(),
                            kind: EventKind::Updated(message),
                        });
                    }
                } else if event["subtype"] == "message_deleted" {
                    let key = self.key(
                        required(event, "channel")?,
                        event["previous_message"]["thread_ts"]
                            .as_str()
                            .map(str::to_owned),
                    )?;
                    events.push(Event {
                        id: required(&value, "event_id")?.into(),
                        kind: EventKind::Deleted(MessageRef {
                            conversation: key,
                            id: required(event, "deleted_ts")?.into(),
                        }),
                    });
                } else if let Some(message) = self.message(event)? {
                    events.push(Event {
                        id: format!(
                            "message:{}:{}",
                            message.reference.conversation.channel, message.reference.id
                        ),
                        kind: EventKind::Message(message),
                    });
                }
            }
            "reaction_added" | "reaction_removed" => {
                let target = &event["item"];
                if target["type"] == "message" {
                    let emoji = required(event, "reaction")?.to_owned();
                    let change = if event["type"] == "reaction_added" {
                        ReactionChange::Added(emoji)
                    } else {
                        ReactionChange::Removed(emoji)
                    };
                    events.push(Event {
                        id: required(&value, "event_id")?.into(),
                        kind: EventKind::Reaction(ReactionEvent {
                            target: MessageRef {
                                conversation: self.key(required(target, "channel")?, None)?,
                                id: required(target, "ts")?.into(),
                            },
                            actor: Self::user(&event["user"])?,
                            change,
                        }),
                    });
                }
            }
            "agent_session_stopped"
            | "agent_session_title_changed"
            | "app_context_changed"
            | "assistant_thread_context_changed" => {
                let context = &event["assistant_thread"];
                let channel = context["channel_id"]
                    .as_str()
                    .or_else(|| event["channel"].as_str())
                    .ok_or(Error::InvalidInput("Slack control channel"))?;
                let thread = context["thread_ts"]
                    .as_str()
                    .or_else(|| event["thread_ts"].as_str())
                    .map(str::to_owned);
                let user = if event["user"].is_null() {
                    &context["user_id"]
                } else {
                    &event["user"]
                };
                let actor = if user.is_null() {
                    None
                } else {
                    Some(Self::user(user)?)
                };
                if event["type"] == "agent_session_stopped" && actor.is_none() {
                    return Err(Error::InvalidInput("Slack stop actor"));
                }
                let action = match event["type"].as_str() {
                    Some("agent_session_stopped") => Control::Stop,
                    Some("agent_session_title_changed") => Control::Title(
                        event["title"]
                            .as_str()
                            .or_else(|| context["title"].as_str())
                            .unwrap_or_default()
                            .into(),
                    ),
                    _ => Control::View(
                        context["context"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.into())))
                            .collect(),
                    ),
                };
                events.push(Event {
                    id: required(&value, "event_id")?.into(),
                    kind: EventKind::Control {
                        conversation: self.key(channel, thread)?,
                        actor,
                        action,
                    },
                });
            }
            _ => {}
        }
        Ok(Ingress {
            response: WebhookResponse::json(json!({"ok":true})),
            events,
        })
    }
    pub async fn api_call(&self, method: &str, payload: Value, side_effect: bool) -> Result<Value> {
        if method.is_empty()
            || !method
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.')
        {
            return Err(Error::InvalidInput("Slack API method"));
        }
        let mut request = Request::json(format!("{}/{method}", self.api), self.token()?, &payload);
        // Slack ignores JSON parameters on these legacy reads. Keep encoding in
        // the provider adapter, including the trusted raw-profile escape hatch.
        if matches!(method, "users.info" | "bots.info" | "conversations.replies") {
            let parameters = payload
                .as_object()
                .ok_or(Error::InvalidInput("Slack read parameters"))?;
            if parameters.len() > 16 {
                return Err(Error::InvalidInput("Slack read parameters"));
            }
            let mut query = url::form_urlencoded::Serializer::new(String::new());
            for (key, value) in parameters {
                match value {
                    Value::Null => continue,
                    Value::String(value) => {
                        query.append_pair(key, value);
                    }
                    Value::Bool(_) | Value::Number(_) => {
                        query.append_pair(key, &value.to_string());
                    }
                    _ => return Err(Error::InvalidInput("Slack read parameters")),
                }
            }
            let query = query.finish();
            if query.len() > 8192 {
                return Err(Error::InvalidInput("Slack read parameters"));
            }
            request.method = "GET".into();
            request.url.push('?');
            request.url.push_str(&query);
            request.body.clear();
            request.headers.remove("content-type");
        }
        self.execute_api_request(request, side_effect).await
    }
    async fn execute_api_request(&self, request: Request, side_effect: bool) -> Result<Value> {
        identity::execute(&self.transport, request, side_effect).await
    }
    pub async fn lookup_user(&self, id: &str) -> Result<User> {
        let response = self
            .api_call("users.info", json!({"user":id}), false)
            .await?;
        Ok(User {
            id: required(&response["user"], "id")?.into(),
            display_name: response["user"]["profile"]["display_name"]
                .as_str()
                .filter(|v| !v.is_empty())
                .or_else(|| response["user"]["real_name"].as_str())
                .map(str::to_owned),
            is_bot: response["user"]["is_bot"].as_bool().unwrap_or(false),
        })
    }
    pub async fn set_status(&self, target: &ConversationKey, status: &str) -> Result<()> {
        self.set_agent_surface(
            target,
            "agents.sessions.setStatus",
            "assistant.threads.setStatus",
            json!({"channel_id":target.channel,"thread_ts":target.thread,"status":status}),
        )
        .await
    }
    pub async fn set_title(&self, target: &ConversationKey, title: &str) -> Result<()> {
        if title.is_empty() || title.chars().count() > 250 {
            return Err(Error::InvalidInput("Slack agent title"));
        }
        self.set_agent_surface(
            target,
            "agents.sessions.rename",
            "assistant.threads.setTitle",
            json!({"channel_id":target.channel,"thread_ts":target.thread,"title":title}),
        )
        .await
    }
    async fn set_agent_surface(
        &self,
        target: &ConversationKey,
        current: &str,
        compatibility: &str,
        payload: Value,
    ) -> Result<()> {
        self.check_scope(target)?;
        if target.thread.is_none() {
            return Err(Error::Unsupported("Slack agent thread"));
        }
        match self.api_call(current, payload.clone(), true).await {
            // An explicit unknown-method rejection proves no side effect occurred.
            Err(Error::Rejected { code }) if code == "unknown_method" => {
                self.api_call(compatibility, payload, true).await?;
            }
            result => {
                result?;
            }
        }
        Ok(())
    }
    pub fn manifest(&self, url: &str) -> Result<Value> {
        validate_api_origin(url)?;
        Ok(
            json!({"display_information":{"name":"Channelkit"},"features":{"bot_user":{"display_name":"Channelkit","always_online":false}},"oauth_config":{"scopes":{"bot":["app_mentions:read","chat:write","channels:history","groups:history","im:history","mpim:history","reactions:read","reactions:write","files:read","files:write","users:read"]}},"settings":{"event_subscriptions":{"request_url":url,"bot_events":["app_mention","message.channels","message.groups","message.im","message.mpim","reaction_added","reaction_removed"]}}}),
        )
    }
    async fn stream_post_edit(
        &self,
        target: &ConversationKey,
        stream: &mut TextStream,
        cancel: &CancellationToken,
        deadline: tokio::time::Instant,
    ) -> Result<Receipt> {
        let mut output = String::new();
        let mut confirmed = Vec::<MessageRef>::new();
        let mut last_write = tokio::time::Instant::now();
        let mut dirty = false;
        let result: Result<()> = async {
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                if chunk.is_empty() {
                    continue;
                }
                output.push_str(&chunk);
                dirty = true;
                if confirmed.is_empty()
                    || last_write.elapsed() >= std::time::Duration::from_millis(500)
                {
                    self.sync_stream_parts(target, &output, &mut confirmed, cancel, deadline)
                        .await?;
                    last_write = tokio::time::Instant::now();
                    dirty = false;
                }
            }
            if output.is_empty() {
                return Err(Error::InvalidInput("empty stream"));
            }
            if dirty {
                self.sync_stream_parts(target, &output, &mut confirmed, cancel, deadline)
                    .await?;
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            return if confirmed.is_empty() {
                Err(error)
            } else {
                Err(Error::PartialDelivery {
                    confirmed,
                    source: Box::new(error),
                })
            };
        }
        Ok(Receipt {
            messages: confirmed,
            status: DeliveryStatus::Accepted,
        })
    }
    async fn sync_stream_parts(
        &self,
        target: &ConversationKey,
        output: &str,
        confirmed: &mut Vec<MessageRef>,
        cancel: &CancellationToken,
        deadline: tokio::time::Instant,
    ) -> Result<()> {
        for (index, part) in split_markdown(output, 12000)?.into_iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(Error::DeadlineExceeded);
            }
            if let Some(reference) = confirmed.get(index) {
                self.edit(reference, Content::Markdown(part)).await?;
            } else {
                let receipt = self.post(target, Content::Markdown(part)).await?;
                confirmed.extend(receipt.messages);
            }
        }
        Ok(())
    }
    /// Download a private file within the caller ceiling and [`MAX_DOWNLOAD_BYTES`].
    /// Larger host budgets are capped; they do not reject a smaller file.
    pub async fn download(&self, attachment: &Attachment, max_bytes: usize) -> Result<Vec<u8>> {
        if max_bytes == 0 {
            return Err(Error::InvalidInput("download limit"));
        }
        let max_bytes = max_bytes.min(MAX_DOWNLOAD_BYTES);
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("file", &attachment.id)
            .finish();
        let result = self
            .execute_api_request(
                Request {
                    method: "GET".into(),
                    url: format!("{}/files.info?{query}", self.api),
                    headers: std::collections::BTreeMap::from([(
                        "authorization".into(),
                        format!("Bearer {}", self.token()?),
                    )]),
                    body: vec![],
                    max_response_bytes: 1024 * 1024,
                },
                false,
            )
            .await?;
        let file = &result["file"];
        let source = file["url_private_download"]
            .as_str()
            .filter(|url| !url.is_empty())
            .or_else(|| file["url_private"].as_str().filter(|url| !url.is_empty()))
            .ok_or(Error::InvalidResponse)?;
        let mut url = url::Url::parse(source).map_err(|_| Error::InvalidResponse)?;
        let mut redirects = 0;
        loop {
            validate_slack_media_url(url.as_str())?;
            let response = self
                .transport
                .execute(Request {
                    method: "GET".into(),
                    url: url.to_string(),
                    headers: std::collections::BTreeMap::from([(
                        "authorization".into(),
                        format!("Bearer {}", self.token()?),
                    )]),
                    body: vec![],
                    max_response_bytes: max_bytes,
                })
                .await?;
            if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
                if redirects >= 3 {
                    return Err(Error::Capacity("Slack media redirects"));
                }
                let destination = response
                    .headers
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case("location"))
                    .map(|(_, value)| value)
                    .ok_or(Error::InvalidResponse)?;
                url = url.join(destination).map_err(|_| Error::InvalidResponse)?;
                // Explicit provider redirects retain credentials only within the original
                // Slack file-host allowlist. The shared transport never follows redirects.
                validate_slack_media_url(url.as_str())?;
                redirects += 1;
                continue;
            }
            if response.status / 100 != 2 {
                return Err(Error::Rejected {
                    // Preserve the safe status without exposing private URLs, headers or bodies.
                    code: format!("media_http_{}", response.status),
                });
            }
            return Ok(response.body);
        }
    }
}
fn validate_slack_media_url(value: &str) -> Result<()> {
    let url = url::Url::parse(value).map_err(|_| Error::InvalidResponse)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
        || !matches!(
            url.host_str(),
            Some("files.slack.com" | "files-pri.slack.com")
        )
    {
        return Err(Error::InvalidResponse);
    }
    Ok(())
}
fn safe_code(code: &str) -> String {
    if code.len() <= 100 && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        code.into()
    } else {
        "provider_error".into()
    }
}
fn required<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value[field]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or(Error::InvalidInput("Slack event field"))
}
fn render(content: &Content) -> Result<Value> {
    content.validate()?;
    match content {
        Content::Text(text) => Ok(json!({"text":text,"mrkdwn":false})),
        Content::Markdown(text) => Ok(
            json!({"text":text.chars().take(4000).collect::<String>(),"blocks":[{"type":"markdown","text":text}]}),
        ),
        Content::Ui(ui) => {
            let mut payloads = ui::ui_payloads(ui)?;
            if payloads.len() != 1 {
                return Err(Error::Capacity("Slack rich message requires one message"));
            }
            Ok(payloads.remove(0))
        }
        Content::Card(card) => {
            if card.title.chars().count() > 150 || card.body.chars().count() > 3000 {
                return Err(Error::InvalidInput("Slack card bounds"));
            }
            let mut blocks = vec![
                json!({"type":"header","text":{"type":"plain_text","text":card.title}}),
                json!({"type":"section","text":{"type":"plain_text","text":card.body}}),
            ];
            if !card.actions.is_empty() {
                blocks.push(json!({"type":"actions","elements":card.actions.iter().map(|b| json!({"type":"button","action_id":b.id,"value":b.id,"text":{"type":"plain_text","text":b.label}})).collect::<Vec<_>>()}));
            }
            Ok(json!({"text":format!("{}\n{}",card.title,card.body),"blocks":blocks}))
        }
    }
}
#[channelkit::async_trait]
impl Adapter for Slack {
    fn plan_ui(&self, ui: &Ui) -> Result<UiPlan> {
        ui.validate()?;
        if ui::native(ui).is_none() {
            return UiPlan::new(ui, |_| UiSupport::TextFallback);
        }
        let mut table_seen = false;
        UiPlan::new(ui, |b| match b {
            UiBlock::Table(_) if std::mem::replace(&mut table_seen, true) => UiSupport::Emulated,
            UiBlock::Heading(_)
            | UiBlock::Text(_)
            | UiBlock::Actions(_)
            | UiBlock::Select { .. }
            | UiBlock::Table(_)
            | UiBlock::Context(_)
            | UiBlock::Fields(_)
            | UiBlock::Divider
            | UiBlock::Image { .. } => UiSupport::Native,
            _ => UiSupport::Emulated,
        })
    }
    async fn post_ui_with_policy(
        &self,
        target: &ConversationKey,
        ui: Ui,
        policy: UiPolicy,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        if policy == UiPolicy::TextOnly {
            ui.validate()?;
            return self.post(target, Content::Text(ui.fallback)).await;
        }
        self.plan_ui(&ui)?.check(policy)?;
        if policy == UiPolicy::RequireNative
            || policy == UiPolicy::RequireInteractive && ui.interactive()
        {
            let payload = ui::native(&ui).ok_or(Error::Unsupported("Slack native UI"))?;
            return self
                .post_payloads(target, vec![payload], &SlackPostOptions::default(), None)
                .await;
        }
        self.post(target, Content::Ui(ui)).await
    }

    fn provider(&self) -> Provider {
        Provider::Slack
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        if self.token.is_none() {
            return Capabilities {
                reactions: Support::Unsupported,
                edit: Support::Unsupported,
                delete: Support::Unsupported,
                history: Support::Unsupported,
                streaming: Support::Unsupported,
                typing: Support::Unsupported,
                media: Support::Unsupported,
            };
        }
        Capabilities {
            reactions: Support::Native,
            edit: Support::Native,
            delete: Support::Native,
            history: Support::Native,
            streaming: Support::Conditional,
            typing: Support::Conditional,
            media: Support::Native,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        self.receive_with_context(request)
            .map(|parsed| parsed.ingress)
    }
    async fn post(&self, target: &ConversationKey, content: Content) -> Result<Receipt> {
        self.post_with_options(target, content, &SlackPostOptions::default())
            .await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        self.check_scope(&target.conversation)?;
        let emoji = emoji.ok_or(Error::Unsupported(
            "Slack removal requires emoji; use remove_reaction",
        ))?;
        let name = match emoji {
            "👍" | "+1" => "thumbsup",
            "👎" | "-1" => "thumbsdown",
            "❤️" => "heart",
            other => other.trim_matches(':'),
        };
        if name.is_empty() || name.len() > 100 {
            return Err(Error::InvalidInput("reaction emoji"));
        }
        match self
            .api_call(
                "reactions.add",
                json!({"channel":target.conversation.channel,"timestamp":target.id,"name":name}),
                false,
            )
            .await
        {
            Err(Error::Rejected { code }) if code == "already_reacted" => Ok(()),
            result => result.map(|_| ()),
        }
    }
    async fn edit(&self, target: &MessageRef, content: Content) -> Result<()> {
        self.edit_content(target, content).await
    }
    async fn delete(&self, target: &MessageRef) -> Result<()> {
        self.check_scope(&target.conversation)?;
        self.api_call(
            "chat.delete",
            json!({"channel":target.conversation.channel,"ts":target.id}),
            false,
        )
        .await?;
        Ok(())
    }
    async fn typing(&self, target: &MessageRef) -> Result<()> {
        self.check_scope(&target.conversation)?;
        if target.conversation.thread.is_none() {
            return Err(Error::Unsupported(
                "Slack assistant typing requires a thread",
            ));
        }
        self.set_status(&target.conversation, "Thinking…").await
    }
    async fn history(
        &self,
        target: &ConversationKey,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<HistoryPage> {
        let page = self.history_with_context(target, cursor, limit).await?;
        Ok(HistoryPage {
            messages: page
                .messages
                .into_iter()
                .map(|entry| entry.message)
                .collect(),
            next_cursor: page.next_cursor,
            complete: page.complete,
            native: true,
        })
    }

    async fn stream(
        &self,
        target: &ConversationKey,
        stream: TextStream,
        cancel: CancellationToken,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        let deadline = tokio::time::Instant::now() + MAX_STREAM_DURATION;
        let mut stream = bounded_stream(stream, cancel.clone());
        if !target.channel.starts_with('D') || target.thread.is_none() {
            return self
                .stream_post_edit(target, &mut stream, &cancel, deadline)
                .await;
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let started = match self
            .api_call(
                "chat.startStream",
                json!({"channel":target.channel,"thread_ts":target.thread}),
                true,
            )
            .await
        {
            Err(Error::Rejected { code }) if code == "channel_type_not_supported" => {
                return self
                    .stream_post_edit(target, &mut stream, &cancel, deadline)
                    .await;
            }
            result => result?,
        };
        let ts = started["ts"]
            .as_str()
            .ok_or(Error::DeliveryUnknown)?
            .to_owned();
        let mut outcome = Ok(());
        loop {
            match stream.next().await {
                Some(Ok(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    let parts = match split_text(&chunk, 12000) {
                        Ok(parts) => parts,
                        Err(error) => {
                            outcome = Err(error);
                            break;
                        }
                    };
                    for part in parts {
                        if cancel.is_cancelled() {
                            outcome = Err(Error::Cancelled);
                            break;
                        }
                        if tokio::time::Instant::now() >= deadline {
                            outcome = Err(Error::DeadlineExceeded);
                            break;
                        }
                        if let Err(error) = self
                            .api_call(
                                "chat.appendStream",
                                json!({"channel":target.channel,"ts":ts,"markdown_text":part}),
                                true,
                            )
                            .await
                        {
                            outcome = Err(error);
                            break;
                        }
                    }
                    if outcome.is_err() {
                        break;
                    }
                }
                Some(Err(error)) => {
                    outcome = Err(error);
                    break;
                }
                None => break,
            }
        }
        let stopped = self
            .api_call(
                "chat.stopStream",
                json!({"channel":target.channel,"ts":ts}),
                false,
            )
            .await;
        if let Err(error) = outcome.and(stopped.map(|_| ())) {
            return Err(Error::PartialDelivery {
                confirmed: vec![MessageRef {
                    conversation: target.clone(),
                    id: ts,
                }],
                source: Box::new(error),
            });
        }
        Ok(Receipt {
            messages: vec![MessageRef {
                conversation: target.clone(),
                id: ts,
            }],
            status: DeliveryStatus::Accepted,
        })
    }
    async fn stream_reply(
        &self,
        source: &Message,
        stream: TextStream,
        cancel: CancellationToken,
    ) -> Result<Receipt> {
        self.stream(&source.reference.conversation, stream, cancel)
            .await
    }
}
impl Slack {
    pub async fn remove_reaction(&self, target: &MessageRef, emoji: &str) -> Result<()> {
        self.check_scope(&target.conversation)?;
        self.api_call("reactions.remove",json!({"channel":target.conversation.channel,"timestamp":target.id,"name":emoji.trim_matches(':')}),false).await?;
        Ok(())
    }
}

#[doc = include_str!("../docs/slack.md")]
pub mod guide {}

/// Verify original HTTP bytes with a host-supplied trusted UTC timestamp.
/// This does not acknowledge host acceptance or authorize provider operations.
pub fn verify_signature(secret: &str, request: &WebhookRequest, now: u64) -> Result<()> {
    if secret.is_empty() || secret.len() > 4096 {
        return Err(Error::InvalidInput("Slack signing secret"));
    }
    request.validate()?;
    if request.method != "POST" {
        return Err(Error::InvalidInput("Slack webhook method"));
    }
    let timestamp = request
        .header_value("x-slack-request-timestamp")
        .ok_or(Error::Authentication)?;
    let sent = timestamp
        .parse::<u64>()
        .map_err(|_| Error::Authentication)?;
    if now.abs_diff(sent) > 300 {
        return Err(Error::Authentication);
    }
    let signature = request
        .header_value("x-slack-signature")
        .and_then(|v| v.strip_prefix("v0="))
        .filter(|v| v.len() == 64)
        .ok_or(Error::Authentication)?;
    let signature = hex::decode(signature).map_err(|_| Error::Authentication)?;
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| Error::Authentication)?;
    mac.update(format!("v0:{timestamp}:").as_bytes());
    mac.update(&request.body);
    mac.verify_slice(&signature)
        .map_err(|_| Error::Authentication)
}
