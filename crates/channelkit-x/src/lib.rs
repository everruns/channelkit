//! X user-context API v2 delivery and signed Account Activity webhooks.
use base64::{Engine, prelude::BASE64_STANDARD};
use channelkit::{
    http::{
        SharedTransport,
        provider::{self, Authorization, JsonClient, TokenProvider},
    },
    *,
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;

#[derive(Clone)]
pub struct X {
    installation: String,
    user: String,
    secret: String,
    client: JsonClient,
}
impl X {
    /// `token` must be a user-context access token, not an app-only bearer token.
    pub fn new(
        installation: impl Into<String>,
        user: impl Into<String>,
        token: impl Into<String>,
        consumer_secret: impl Into<String>,
    ) -> Result<Self> {
        let adapter = Self {
            installation: installation.into(),
            user: user.into(),
            secret: consumer_secret.into(),
            client: JsonClient::new("https://api.x.com", token, Authorization::Bearer)?,
        };
        provider::decimal(&adapter.user)?;
        provider::validate_secret(&adapter.secret)?;
        adapter.key("public", None)?;
        Ok(adapter)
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
    fn key(&self, channel: &str, thread: Option<String>) -> Result<ConversationKey> {
        ConversationKey::new(Provider::X, &self.installation, channel, thread)
    }
    fn target<'a>(&self, key: &'a ConversationKey) -> Result<Option<&'a str>> {
        self.check_scope(key)?;
        if key.channel == "public" {
            if let Some(thread) = &key.thread {
                provider::decimal(thread)?;
            }
            Ok(None)
        } else if let Some(peer) = key.channel.strip_prefix("dm:") {
            provider::decimal(peer)?;
            if key.thread.is_some() || peer == self.user {
                return Err(Error::Scope);
            }
            Ok(Some(peer))
        } else {
            Err(Error::Scope)
        }
    }
    fn signature(&self, body: &[u8]) -> Result<Hmac<Sha256>> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes())
            .map_err(|_| Error::Authentication)?;
        mac.update(body);
        Ok(mac)
    }
    async fn send(
        &self,
        key: &ConversationKey,
        text: String,
        reply: Option<&str>,
    ) -> Result<Receipt> {
        let mut body = json!({"text":text});
        let response = if let Some(peer) = self.target(key)? {
            self.client
                .call(
                    "POST",
                    &["2", "dm_conversations", "with", peer, "messages"],
                    &[],
                    Some(body),
                    true,
                )
                .await?
        } else {
            if let Some(id) = reply {
                provider::decimal(id)?;
                body["reply"] = json!({"in_reply_to_tweet_id":id});
            }
            self.client
                .call("POST", &["2", "tweets"], &[], Some(body), true)
                .await?
        };
        provider::receipt(
            key,
            response.value["data"]
                .get("id")
                .or_else(|| response.value["data"].get("dm_event_id"))
                .unwrap_or(&Value::Null),
        )
    }
}
fn id(value: &Value) -> Result<String> {
    let id = provider::identifier(value)?;
    provider::decimal(&id)?;
    Ok(id)
}
#[async_trait]
impl Adapter for X {
    fn provider(&self) -> Provider {
        Provider::X
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Conditional,
            edit: Support::Unsupported,
            delete: Support::Conditional,
            history: Support::Unsupported,
            streaming: Support::Emulated,
            typing: Support::Unsupported,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        request.validate()?;
        if request.method == "GET" {
            let token = request
                .query
                .get("crc_token")
                .filter(|v| !v.is_empty() && v.len() <= 1024)
                .ok_or(Error::Authentication)?;
            let signature =
                BASE64_STANDARD.encode(self.signature(token.as_bytes())?.finalize().into_bytes());
            return Ok(Ingress {
                response: WebhookResponse::json(
                    json!({"response_token":format!("sha256={signature}")}),
                ),
                events: vec![],
            });
        }
        let supplied = request
            .header_value("x-twitter-webhooks-signature")
            .and_then(|v| v.strip_prefix("sha256="))
            .ok_or(Error::Authentication)?;
        let signature = BASE64_STANDARD
            .decode(supplied)
            .map_err(|_| Error::Authentication)?;
        self.signature(&request.body)?
            .verify_slice(&signature)
            .map_err(|_| Error::Authentication)?;
        let body = provider::json_webhook(request)?;
        if body["for_user_id"] != self.user {
            return Err(Error::Scope);
        }
        let mut events = vec![];
        if let Some(tweets) = body["tweet_create_events"].as_array() {
            for tweet in tweets {
                let author = id(&tweet["user"]["id_str"])?;
                if author == self.user {
                    continue;
                }
                let mentioned = tweet["extended_tweet"]["entities"]["user_mentions"]
                    .as_array()
                    .or_else(|| tweet["entities"]["user_mentions"].as_array())
                    .is_some_and(|rows| rows.iter().any(|row| row["id_str"] == self.user));
                if !mentioned && tweet["in_reply_to_user_id_str"] != self.user {
                    continue;
                }
                let message_id = id(&tweet["id_str"])?;
                let root = tweet["conversation_id_str"].as_str().unwrap_or(&message_id);
                provider::decimal(root)?;
                let message = Message {
                    reference: MessageRef {
                        conversation: self.key("public", Some(root.into()))?,
                        id: message_id.clone(),
                    },
                    author: User {
                        id: author,
                        display_name: tweet["user"]["screen_name"].as_str().map(Into::into),
                        is_bot: false,
                    },
                    text: tweet["extended_tweet"]["full_text"]
                        .as_str()
                        .or_else(|| tweet["text"].as_str())
                        .unwrap_or_default()
                        .into(),
                    attachments: vec![],
                    direct: false,
                    mentioned,
                    reply_to: tweet["in_reply_to_status_id_str"].as_str().map(Into::into),
                    timestamp: None,
                };
                events.push(Event {
                    id: format!("x:post:{message_id}"),
                    kind: EventKind::Message(message),
                });
            }
        }
        if let Some(rows) = body["favorite_events"].as_array() {
            for row in rows {
                let actor = id(&row["user"]["id_str"])?;
                if actor == self.user {
                    continue;
                }
                let post = &row["favorited_status"];
                if post["user"]["id_str"] != self.user {
                    continue;
                }
                let post_id = id(&post["id_str"])?;
                events.push(Event {
                    id: format!("x:like:{}", provider::identifier(&row["id"])?),
                    kind: EventKind::Reaction(ReactionEvent {
                        target: MessageRef {
                            conversation: self.key("public", None)?,
                            id: post_id,
                        },
                        actor: User {
                            id: actor,
                            display_name: None,
                            is_bot: false,
                        },
                        change: ReactionChange::Added("👍".into()),
                    }),
                });
            }
        }
        if let Some(rows) = body["direct_message_events"].as_array() {
            for row in rows {
                if row["type"] != "message_create" {
                    continue;
                }
                let data = &row["message_create"];
                let author = id(&data["sender_id"])?;
                if author == self.user {
                    continue;
                }
                if data["target"]["recipient_id"] != self.user {
                    return Err(Error::Scope);
                }
                let message_id = id(&row["id"])?;
                let key = self.key(&format!("dm:{author}"), None)?;
                let message = Message {
                    reference: MessageRef {
                        conversation: key,
                        id: message_id.clone(),
                    },
                    author: User {
                        id: author,
                        display_name: None,
                        is_bot: false,
                    },
                    text: provider::required(&data["message_data"], "text")?.into(),
                    attachments: vec![],
                    direct: true,
                    mentioned: false,
                    reply_to: None,
                    timestamp: None,
                };
                events.push(Event {
                    id: format!("x:dm:{message_id}"),
                    kind: EventKind::Message(message),
                });
            }
        }
        Ok(Ingress {
            response: WebhookResponse::json(json!({})),
            events,
        })
    }
    async fn post(&self, key: &ConversationKey, content: Content) -> Result<Receipt> {
        self.send(key, provider::text(content)?, key.thread.as_deref())
            .await
    }
    async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        self.send(
            &source.reference.conversation,
            provider::text(content)?,
            Some(&source.reference.id),
        )
        .await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        if self.target(&target.conversation)?.is_some() {
            return Err(Error::Unsupported("X DM reactions"));
        }
        provider::decimal(&target.id)?;
        let expected = emoji.is_some();
        let response = match emoji {
            Some("👍" | "+1" | "thumbsup" | "❤️" | "❤" | "heart" | "like") => {
                self.client
                    .call(
                        "POST",
                        &["2", "users", &self.user, "likes"],
                        &[],
                        Some(json!({"tweet_id":target.id})),
                        true,
                    )
                    .await?
            }
            None => {
                self.client
                    .call(
                        "DELETE",
                        &["2", "users", &self.user, "likes", &target.id],
                        &[],
                        None,
                        true,
                    )
                    .await?
            }
            _ => return Err(Error::Unsupported("X supports likes only")),
        };
        if response.value["data"]["liked"] != expected {
            return Err(Error::DeliveryUnknown);
        }
        Ok(())
    }
    async fn delete(&self, target: &MessageRef) -> Result<()> {
        if self.target(&target.conversation)?.is_some() {
            return Err(Error::Unsupported("X DM deletion"));
        }
        provider::decimal(&target.id)?;
        self.client
            .call("DELETE", &["2", "tweets", &target.id], &[], None, true)
            .await?;
        Ok(())
    }
}
#[doc=include_str!("../docs/x.md")]
pub mod guide {}
