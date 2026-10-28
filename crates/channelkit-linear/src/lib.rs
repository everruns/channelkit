//! Linear comments and append-only Agent Activities. Hosts own OAuth refresh and execution.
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

#[derive(Clone)]
pub struct Linear {
    installation: String,
    organization: String,
    user: String,
    secret: String,
    client: JsonClient,
    clock: provider::Clock,
}
/// Semantic activity kinds supported by Linear's public Agent API.
#[derive(Clone, Copy)]
pub enum Activity {
    Thought,
    Response,
    Elicitation,
    Error,
}
impl Activity {
    fn name(self) -> &'static str {
        match self {
            Self::Thought => "thought",
            Self::Response => "response",
            Self::Elicitation => "elicitation",
            Self::Error => "error",
        }
    }
}
impl Linear {
    /// OAuth user token. Personal API keys use `personal_token` instead.
    pub fn new(
        installation: impl Into<String>,
        organization: impl Into<String>,
        user: impl Into<String>,
        token: impl Into<String>,
        secret: impl Into<String>,
    ) -> Result<Self> {
        let adapter = Self {
            installation: installation.into(),
            organization: organization.into(),
            user: user.into(),
            secret: secret.into(),
            client: JsonClient::new("https://api.linear.app", token, Authorization::Bearer)?,
            clock: Arc::new(provider::unix_now),
        };
        for value in [&adapter.organization, &adapter.user, &adapter.secret] {
            provider::validate_secret(value)?;
        }
        ConversationKey::new(Provider::Linear, &adapter.installation, "validate", None)?;
        Ok(adapter)
    }
    pub fn personal_token(mut self, token: impl Into<String>) -> Result<Self> {
        self.client = JsonClient::new("https://api.linear.app", token, Authorization::Raw)?;
        Ok(self)
    }
    pub fn api_origin(mut self, origin: &str) -> Result<Self> {
        self.client = self.client.api_origin(origin)?;
        Ok(self)
    }
    pub fn transport(mut self, transport: SharedTransport) -> Self {
        self.client = self.client.transport(transport);
        self
    }
    pub fn token_provider(mut self, token: Arc<dyn TokenProvider>) -> Self {
        self.client = self.client.token_provider(token);
        self
    }
    pub fn clock(mut self, clock: provider::Clock) -> Self {
        self.clock = clock;
        self
    }
    async fn query(&self, query: &str, variables: Value, mutation: bool) -> Result<Value> {
        let body = self
            .client
            .call(
                "POST",
                &["graphql"],
                &[],
                Some(json!({"query":query,"variables":variables})),
                mutation,
            )
            .await?
            .value;
        if body
            .get("errors")
            .is_some_and(|v| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()))
        {
            return Err(if mutation {
                Error::DeliveryUnknown
            } else {
                Error::Rejected {
                    code: "linear_graphql".into(),
                }
            });
        }
        body.get("data").cloned().ok_or(if mutation {
            Error::DeliveryUnknown
        } else {
            Error::InvalidResponse
        })
    }
    async fn scope(&self, key: &ConversationKey) -> Result<()> {
        self.check_scope(key)?;
        let data = self
            .query(
                "query($id:String!){issue(id:$id){id team{organization{id}}}}",
                json!({"id":key.channel}),
                false,
            )
            .await?;
        if data["issue"]["id"] != key.channel
            || data["issue"]["team"]["organization"]["id"] != self.organization
        {
            return Err(Error::Scope);
        }
        Ok(())
    }
    fn thread<'a>(&self, key: &'a ConversationKey) -> Result<Option<(&'a str, &'a str)>> {
        self.check_scope(key)?;
        match key.thread.as_deref() {
            None => Ok(None),
            Some(thread) => {
                let (kind, id) = thread
                    .split_once(':')
                    .ok_or(Error::InvalidInput("Linear thread"))?;
                if !matches!(kind, "comment" | "session") || id.is_empty() {
                    return Err(Error::InvalidInput("Linear thread"));
                }
                Ok(Some((kind, id)))
            }
        }
    }
    async fn comment_scope(&self, target: &MessageRef) -> Result<()> {
        self.scope(&target.conversation).await?;
        let thread = self.thread(&target.conversation)?;
        if matches!(thread, Some(("session", _))) {
            return Err(Error::Unsupported("Linear activities are append-only"));
        }
        let data = self
            .query(
                "query($id:String!){comment(id:$id){id issue{id} parent{id}}}",
                json!({"id":target.id}),
                false,
            )
            .await?;
        if data["comment"]["id"] != target.id
            || data["comment"]["issue"]["id"] != target.conversation.channel
        {
            return Err(Error::Scope);
        }
        if let Some((_, root)) = thread
            && data["comment"]["id"] != root
            && data["comment"]["parent"]["id"] != root
        {
            return Err(Error::Scope);
        }
        Ok(())
    }
    /// Elicitation requests user input; the host persists and resumes its own pending work.
    pub async fn activity(
        &self,
        key: &ConversationKey,
        kind: Activity,
        body: impl Into<String>,
    ) -> Result<Receipt> {
        let body = provider::text(Content::Markdown(body.into()))?;
        let Some(("session", session)) = self.thread(key)? else {
            return Err(Error::InvalidInput("Linear agent session"));
        };
        self.scope(key).await?;
        let data = self
            .query(
                "query($id:String!){agentSession(id:$id){issue{id}}}",
                json!({"id":session}),
                false,
            )
            .await?;
        if data["agentSession"]["issue"]["id"] != key.channel {
            return Err(Error::Scope);
        }
        let data=self.query("mutation($input:AgentActivityCreateInput!){agentActivityCreate(input:$input){success agentActivity{id}}}",json!({"input":{"agentSessionId":session,"content":{"type":kind.name(),"body":body}}}),true).await?;
        let mut receipt = accepted(key, &data["agentActivityCreate"], "agentActivity")?;
        receipt.messages[0].id = format!("activity:{}", receipt.messages[0].id);
        Ok(receipt)
    }
}
fn accepted(key: &ConversationKey, payload: &Value, entity: &str) -> Result<Receipt> {
    if payload["success"] != true {
        return Err(Error::DeliveryUnknown);
    }
    provider::receipt(key, &payload[entity]["id"])
}
#[async_trait]
impl Adapter for Linear {
    fn provider(&self) -> Provider {
        Provider::Linear
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Conditional,
            edit: Support::Conditional,
            delete: Support::Conditional,
            history: Support::Unsupported,
            streaming: Support::Emulated,
            typing: Support::Unsupported,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        provider::verify_hmac_hex(request, "linear-signature", &self.secret, "")?;
        let body = provider::json_webhook(request)?;
        if body["organizationId"] != self.organization {
            return Err(Error::Scope);
        }
        let timestamp = body["webhookTimestamp"]
            .as_u64()
            .ok_or(Error::Authentication)?;
        if timestamp.abs_diff((self.clock)().saturating_mul(1000)) > 60_000 {
            return Err(Error::Authentication);
        }
        let action = body["action"].as_str().unwrap_or_default();
        let data = &body["data"];
        // Delivery timestamps and webhook endpoint IDs are not semantic event identity.
        let mut semantic = body.clone();
        if let Some(object) = semantic.as_object_mut() {
            object.remove("webhookTimestamp");
            object.remove("webhookId");
        }
        let digest = hex::encode(Sha256::digest(semantic.to_string().as_bytes()));
        let mut events = vec![];
        let kind = if body["type"] == "Comment" {
            let issue = provider::identifier(&data["issueId"])?;
            let id = provider::identifier(&data["id"])?;
            let root = data["parentId"].as_str().unwrap_or(&id);
            let key = ConversationKey::new(
                Provider::Linear,
                &self.installation,
                issue,
                Some(format!("comment:{root}")),
            )?;
            let reference = MessageRef {
                conversation: key,
                id,
            };
            if action == "remove" {
                Some(EventKind::Deleted(reference))
            } else if matches!(action, "create" | "update") {
                let user = provider::identifier(&data["userId"])?;
                if user == self.user {
                    None
                } else {
                    let message = Message {
                        reference,
                        author: User {
                            id: user,
                            display_name: body["actor"]["name"].as_str().map(Into::into),
                            is_bot: false,
                        },
                        text: data["body"].as_str().unwrap_or_default().into(),
                        attachments: vec![],
                        direct: false,
                        mentioned: false,
                        reply_to: data["parentId"].as_str().map(Into::into),
                        timestamp: Some(timestamp / 1000),
                    };
                    Some(if action == "update" {
                        EventKind::Updated(message)
                    } else {
                        EventKind::Message(message)
                    })
                }
            } else {
                None
            }
        } else if body["type"] == "AgentSessionEvent" && matches!(action, "created" | "prompted") {
            let session = &body["agentSession"];
            if body["appUserId"] != self.user || session["appUserId"] != self.user {
                return Err(Error::Scope);
            }
            let key = ConversationKey::new(
                Provider::Linear,
                &self.installation,
                provider::identifier(&session["issue"]["id"])?,
                Some(format!("session:{}", provider::identifier(&session["id"])?)),
            )?;
            let actor = if action == "prompted" {
                &body["agentActivity"]["user"]
            } else {
                &session["creator"]
            };
            let user = provider::identifier(&actor["id"])?;
            if user == self.user {
                None
            } else if body["agentActivity"]["signal"] == "stop" {
                Some(EventKind::Control {
                    conversation: key,
                    actor: Some(User {
                        id: user,
                        display_name: None,
                        is_bot: false,
                    }),
                    action: Control::Stop,
                })
            } else {
                let text = if action == "created" {
                    provider::required(&body, "promptContext")?
                } else {
                    provider::required(&body["agentActivity"]["content"], "body")?
                };
                Some(EventKind::Message(Message {
                    reference: MessageRef {
                        conversation: key,
                        id: if action == "created" {
                            format!("session:{}:created", provider::identifier(&session["id"])?)
                        } else {
                            format!(
                                "activity:{}",
                                provider::identifier(&body["agentActivity"]["id"])?
                            )
                        },
                    },
                    author: User {
                        id: user,
                        display_name: None,
                        is_bot: false,
                    },
                    text: text.into(),
                    attachments: vec![],
                    direct: false,
                    mentioned: true,
                    reply_to: None,
                    timestamp: Some(timestamp / 1000),
                }))
            }
        } else {
            None
        };
        if let Some(kind) = kind {
            events.push(Event {
                id: format!("linear:{digest}"),
                kind,
            });
        }
        Ok(Ingress {
            response: WebhookResponse::json(json!({})),
            events,
        })
    }
    async fn post(&self, key: &ConversationKey, content: Content) -> Result<Receipt> {
        let text = provider::text(content)?;
        if matches!(self.thread(key)?, Some(("session", _))) {
            return self.activity(key, Activity::Response, text).await;
        }
        self.scope(key).await?;
        let mut input = json!({"issueId":key.channel,"body":text});
        if let Some((_, root)) = self.thread(key)? {
            self.comment_scope(&MessageRef {
                conversation: key.clone(),
                id: root.into(),
            })
            .await?;
            input["parentId"] = json!(root);
        }
        let data=self.query("mutation($input:CommentCreateInput!){commentCreate(input:$input){success comment{id}}}",json!({"input":input}),true).await?;
        accepted(key, &data["commentCreate"], "comment")
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        let emoji = emoji
            .filter(|v| !v.is_empty() && v.len() <= 100)
            .ok_or(Error::Unsupported(
                "remove Linear reaction by ID using the host API",
            ))?;
        self.comment_scope(target).await?;
        let data = self
            .query(
                "mutation($input:ReactionCreateInput!){reactionCreate(input:$input){success}}",
                json!({"input":{"commentId":target.id,"emoji":emoji}}),
                true,
            )
            .await?;
        if data["reactionCreate"]["success"] != true {
            return Err(Error::DeliveryUnknown);
        }
        Ok(())
    }
    async fn edit(&self, target: &MessageRef, content: Content) -> Result<()> {
        let text = provider::text(content)?;
        self.comment_scope(target).await?;
        let data=self.query("mutation($id:String!,$input:CommentUpdateInput!){commentUpdate(id:$id,input:$input){success}}",json!({"id":target.id,"input":{"body":text}}),true).await?;
        if data["commentUpdate"]["success"] != true {
            return Err(Error::DeliveryUnknown);
        }
        Ok(())
    }
    async fn delete(&self, target: &MessageRef) -> Result<()> {
        self.comment_scope(target).await?;
        let data = self
            .query(
                "mutation($id:String!){commentDelete(id:$id){success}}",
                json!({"id":target.id}),
                true,
            )
            .await?;
        if data["commentDelete"]["success"] != true {
            return Err(Error::DeliveryUnknown);
        }
        Ok(())
    }
}
#[doc=include_str!("../docs/linear.md")]
pub mod guide {}
