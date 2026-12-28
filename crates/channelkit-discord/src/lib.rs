//! Discord signed interactions, host-owned Gateway dispatches, and REST delivery.
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
mod ui;
use channelkit::{
    http::{
        SharedTransport,
        provider::{self, Authorization, JsonClient, TokenProvider},
    },
    *,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

/// Secret interaction credentials. Deliberately neither Debug nor serializable.
#[derive(Clone)]
pub struct Interaction {
    pub token: String,
    pub channel: String,
    pub expires: u64,
}
/// Host implementations can retain interaction credentials across process restarts.
/// Store keys are opaque and include application and host installation scope.
pub trait InteractionStore: Send + Sync {
    fn put(&self, id: &str, interaction: Interaction, now: u64) -> Result<()>;
    fn get(&self, id: &str) -> Result<Option<Interaction>>;
}
#[derive(Default)]
pub struct MemoryInteractions(Mutex<BTreeMap<String, Interaction>>);
impl InteractionStore for MemoryInteractions {
    fn put(&self, id: &str, interaction: Interaction, now: u64) -> Result<()> {
        let mut rows = self.0.lock().map_err(|_| Error::Transport)?;
        rows.retain(|_, value| value.expires > now);
        if rows.len() >= 1024 && !rows.contains_key(id) {
            return Err(Error::Capacity("Discord interaction credentials"));
        }
        rows.insert(id.into(), interaction);
        Ok(())
    }
    fn get(&self, id: &str) -> Result<Option<Interaction>> {
        Ok(self
            .0
            .lock()
            .map_err(|_| Error::Transport)?
            .get(id)
            .cloned())
    }
}
#[derive(Clone)]
pub struct Discord {
    installation: String,
    application: String,
    guild: String,
    bot: String,
    public_key: Vec<u8>,
    client: JsonClient,
    clock: provider::Clock,
    interactions: Arc<dyn InteractionStore>,
}
impl Discord {
    pub fn new(
        installation: impl Into<String>,
        application: impl Into<String>,
        guild: impl Into<String>,
        bot: impl Into<String>,
        token: impl Into<String>,
        public_key: &str,
    ) -> Result<Self> {
        let public_key =
            hex::decode(public_key).map_err(|_| Error::InvalidInput("Discord public key"))?;
        if public_key.len() != 32 {
            return Err(Error::InvalidInput("Discord public key"));
        }
        let adapter = Self {
            installation: installation.into(),
            application: application.into(),
            guild: guild.into(),
            bot: bot.into(),
            public_key,
            client: JsonClient::new("https://discord.com/api/v10", token, Authorization::Bot)?,
            clock: Arc::new(provider::unix_now),
            interactions: Arc::new(MemoryInteractions::default()),
        };
        for id in [&adapter.application, &adapter.guild, &adapter.bot] {
            provider::decimal(id)?;
        }
        adapter.key("1")?;
        Ok(adapter)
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
    pub fn interaction_store(mut self, store: Arc<dyn InteractionStore>) -> Self {
        self.interactions = store;
        self
    }
    fn interaction_key(&self, id: &str) -> String {
        format!(
            "{}:{}:{}:{id}",
            self.installation.len(),
            self.installation,
            self.application
        )
    }
    fn key(&self, channel: &str) -> Result<ConversationKey> {
        provider::decimal(channel)?;
        ConversationKey::new(Provider::Discord, &self.installation, channel, None)
    }
    fn target(&self, key: &ConversationKey) -> Result<()> {
        self.check_scope(key)?;
        provider::decimal(&key.channel)?;
        if key.thread.is_some() {
            return Err(Error::InvalidInput(
                "Discord threads use their native channel ID",
            ));
        }
        Ok(())
    }
    async fn channel_scope(&self, key: &ConversationKey) -> Result<()> {
        self.target(key)?;
        let body = self
            .client
            .call("GET", &["channels", &key.channel], &[], None, false)
            .await?
            .value;
        if body["guild_id"] != self.guild {
            return Err(Error::Scope);
        }
        Ok(())
    }
    fn user(&self, value: &Value) -> Result<User> {
        let id = provider::identifier(&value["id"])?;
        Ok(User {
            is_bot: value["bot"] == true || id == self.bot,
            id,
            display_name: value["username"].as_str().map(Into::into),
        })
    }
    fn message(&self, value: &Value) -> Result<Message> {
        let key = self.key(provider::required(value, "channel_id")?)?;
        Ok(Message {
            reference: MessageRef {
                conversation: key,
                id: provider::identifier(&value["id"])?,
            },
            author: self.user(&value["author"])?,
            text: value["content"].as_str().unwrap_or_default().into(),
            attachments: vec![],
            direct: false,
            mentioned: value["mentions"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|u| u["id"] == self.bot)),
            reply_to: value["message_reference"]["message_id"]
                .as_str()
                .map(Into::into),
            timestamp: None,
        })
    }
    /// Only call on dispatches from the host's authenticated Discord Gateway session.
    /// The host owns identify/resume/heartbeats, session IDs, intents, and reconnects.
    pub fn receive_gateway_dispatch(
        &self,
        session: &str,
        sequence: u64,
        event: &str,
        data: &Value,
    ) -> Result<Vec<Event>> {
        if session.is_empty() || session.len() > 256 {
            return Err(Error::InvalidInput("Discord Gateway session"));
        }
        if data["guild_id"] != self.guild {
            return Err(Error::Scope);
        }
        let kind = match event {
            "MESSAGE_CREATE" | "MESSAGE_UPDATE" => {
                // Gateway updates can be partial; hydrate missing author/content before normalization.
                if data["author"].is_null() || !data["content"].is_string() {
                    return Err(Error::InvalidInput("hydrate partial Discord message"));
                }
                let message = self.message(data)?;
                if message.author.is_bot {
                    return Ok(vec![]);
                }
                if event == "MESSAGE_UPDATE" {
                    EventKind::Updated(message)
                } else {
                    EventKind::Message(message)
                }
            }
            "MESSAGE_DELETE" => EventKind::Deleted(MessageRef {
                conversation: self.key(provider::required(data, "channel_id")?)?,
                id: provider::identifier(&data["id"])?,
            }),
            "MESSAGE_REACTION_ADD" | "MESSAGE_REACTION_REMOVE" => {
                let user = provider::identifier(&data["user_id"])?;
                if user == self.bot {
                    return Ok(vec![]);
                }
                let emoji = if data["emoji"]["id"].is_null() {
                    provider::required(&data["emoji"], "name")?.into()
                } else {
                    format!(
                        "{}:{}",
                        provider::required(&data["emoji"], "name")?,
                        provider::identifier(&data["emoji"]["id"])?
                    )
                };
                EventKind::Reaction(ReactionEvent {
                    target: MessageRef {
                        conversation: self.key(provider::required(data, "channel_id")?)?,
                        id: provider::identifier(&data["message_id"])?,
                    },
                    actor: User {
                        id: user,
                        display_name: None,
                        is_bot: false,
                    },
                    change: if event.ends_with("ADD") {
                        ReactionChange::Added(emoji)
                    } else {
                        ReactionChange::Removed(emoji)
                    },
                })
            }
            _ => return Ok(vec![]),
        };
        Ok(vec![Event {
            id: format!("discord:gateway:{}:{session}:{sequence}", session.len()),
            kind,
        }])
    }
}
fn payload(content: Content) -> Result<Value> {
    content.validate()?;
    let value = match content {
        Content::Ui(ui) => ui::render(&ui)?,
        Content::Text(text) | Content::Markdown(text) => {
            if text.chars().count() > 2000 {
                return Err(Error::InvalidInput("Discord text exceeds 2000 characters"));
            }
            json!({"content":text})
        }
        Content::Card(card) => {
            if card.title.chars().count() > 256
                || card.body.chars().count() > 4096
                || card.actions.len() > 5
                || card
                    .actions
                    .iter()
                    .any(|a| a.id.chars().count() > 100 || a.label.chars().count() > 80)
            {
                return Err(Error::InvalidInput("Discord card bounds"));
            }
            let components = card
                .actions
                .iter()
                .map(|a| json!({"type":2,"style":1,"custom_id":a.id,"label":a.label}))
                .collect::<Vec<_>>();
            let mut value = json!({"embeds":[{"title":card.title,"description":card.body}]});
            if !components.is_empty() {
                value["components"] = json!([{"type":1,"components":components}]);
            }
            value
        }
    };
    let mut value = value;
    value["allowed_mentions"] = json!({"parse":[]});
    Ok(value)
}
#[async_trait]
impl Adapter for Discord {
    fn plan_ui(&self, ui: &Ui) -> Result<UiPlan> {
        ui.validate()?;
        ui::render(ui)?;
        UiPlan::new(ui, |b| {
            if matches!(
                b,
                UiBlock::Actions(_) | UiBlock::Select { .. } | UiBlock::Image { .. }
            ) {
                UiSupport::Native
            } else {
                UiSupport::Emulated
            }
        })
    }

    fn provider(&self) -> Provider {
        Provider::Discord
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Native,
            edit: Support::Native,
            delete: Support::Native,
            history: Support::Native,
            streaming: Support::Emulated,
            typing: Support::Native,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        request.validate()?;
        if request.method != "POST" {
            return Err(Error::Authentication);
        }
        let timestamp = request
            .header_value("x-signature-timestamp")
            .ok_or(Error::Authentication)?;
        let time = timestamp
            .parse::<u64>()
            .map_err(|_| Error::Authentication)?;
        if time.abs_diff((self.clock)()) > 300 {
            return Err(Error::Authentication);
        }
        let signature = hex::decode(
            request
                .header_value("x-signature-ed25519")
                .ok_or(Error::Authentication)?,
        )
        .map_err(|_| Error::Authentication)?;
        let mut signed = timestamp.as_bytes().to_vec();
        signed.extend_from_slice(&request.body);
        UnparsedPublicKey::new(&ED25519, &self.public_key)
            .verify(&signed, &signature)
            .map_err(|_| Error::Authentication)?;
        let body = provider::json_webhook(request)?;
        if body["type"] == 1 {
            return Ok(Ingress {
                response: WebhookResponse::json(json!({"type":1})),
                events: vec![],
            });
        }
        if body["application_id"] != self.application || body["guild_id"] != self.guild {
            return Err(Error::Scope);
        }
        let key = self.key(provider::required(&body, "channel_id")?)?;
        let user = self.user(&body["member"]["user"])?;
        if user.is_bot {
            return Ok(Ingress {
                response: WebhookResponse::json(json!({"type":6})),
                events: vec![],
            });
        }
        let id = provider::identifier(&body["id"])?;
        let (kind, ack) = match body["type"].as_u64() {
            Some(2) => {
                let token = provider::required(&body, "token")?;
                provider::validate_secret(token)?;
                self.interactions.put(
                    &self.interaction_key(&id),
                    Interaction {
                        token: token.into(),
                        channel: key.channel.clone(),
                        expires: time.min((self.clock)()).saturating_add(14 * 60),
                    },
                    (self.clock)(),
                )?;
                // Options remain structured JSON in command text; never interpolate them into a shell.
                let text = format!(
                    "/{} {}",
                    provider::required(&body["data"], "name")?,
                    body["data"]["options"]
                );
                (
                    EventKind::Message(Message {
                        reference: MessageRef {
                            conversation: key,
                            id: format!("interaction:{id}"),
                        },
                        author: user,
                        text,
                        attachments: vec![],
                        direct: false,
                        mentioned: true,
                        reply_to: None,
                        timestamp: Some(time),
                    }),
                    5,
                )
            }
            Some(3) => (
                EventKind::Action(ActionEvent {
                    conversation: key,
                    actor: user,
                    id: provider::identifier(&body["data"]["custom_id"])?,
                    value: body["data"]["values"].to_string(),
                    message_id: Some(provider::identifier(&body["message"]["id"])?),
                }),
                6,
            ),
            _ => return Err(Error::Unsupported("Discord interaction type")),
        };
        Ok(Ingress {
            response: WebhookResponse::json(json!({"type":ack})),
            events: vec![Event {
                id: format!("discord:interaction:{id}"),
                kind,
            }],
        })
    }
    async fn post(&self, key: &ConversationKey, content: Content) -> Result<Receipt> {
        let body = payload(content)?;
        self.channel_scope(key).await?;
        let response = self
            .client
            .call(
                "POST",
                &["channels", &key.channel, "messages"],
                &[],
                Some(body),
                true,
            )
            .await?;
        provider::receipt(key, &response.value["id"])
    }
    async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        let key = &source.reference.conversation;
        self.target(key)?;
        let mut body = payload(content)?;
        let response = if let Some(id) = source.reference.id.strip_prefix("interaction:") {
            let interaction = self
                .interactions
                .get(&self.interaction_key(id))?
                .ok_or(Error::ReplyWindowClosed)?;
            if interaction.channel != key.channel {
                return Err(Error::Scope);
            }
            if interaction.expires <= (self.clock)() {
                return Err(Error::ReplyWindowClosed);
            }
            self.client
                .call(
                    "PATCH",
                    &[
                        "webhooks",
                        &self.application,
                        &interaction.token,
                        "messages",
                        "@original",
                    ],
                    &[],
                    Some(body),
                    true,
                )
                .await?
        } else {
            provider::decimal(&source.reference.id)?;
            self.channel_scope(key).await?;
            body["message_reference"] =
                json!({"message_id":source.reference.id,"fail_if_not_exists":true});
            self.client
                .call(
                    "POST",
                    &["channels", &key.channel, "messages"],
                    &[],
                    Some(body),
                    true,
                )
                .await?
        };
        provider::receipt(key, &response.value["id"])
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        let emoji = emoji
            .filter(|v| !v.is_empty() && v.len() <= 100)
            .ok_or(Error::Unsupported(
                "use remove_reaction with the original emoji",
            ))?;
        self.channel_scope(&target.conversation).await?;
        provider::decimal(&target.id)?;
        self.client
            .call(
                "PUT",
                &[
                    "channels",
                    &target.conversation.channel,
                    "messages",
                    &target.id,
                    "reactions",
                    emoji,
                    "@me",
                ],
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
    async fn edit(&self, target: &MessageRef, content: Content) -> Result<()> {
        let mut body = payload(content)?;
        // PATCH retains omitted fields. Clear old controls even for a plain replacement.
        let fields = body
            .as_object_mut()
            .ok_or(Error::InvalidInput("Discord edit payload"))?;
        fields.entry("components").or_insert(json!([]));
        fields.entry("embeds").or_insert(json!([]));
        fields.entry("content").or_insert(json!(""));
        self.channel_scope(&target.conversation).await?;
        provider::decimal(&target.id)?;
        self.client
            .call(
                "PATCH",
                &[
                    "channels",
                    &target.conversation.channel,
                    "messages",
                    &target.id,
                ],
                &[],
                Some(body),
                true,
            )
            .await?;
        Ok(())
    }
    async fn delete(&self, target: &MessageRef) -> Result<()> {
        self.channel_scope(&target.conversation).await?;
        provider::decimal(&target.id)?;
        self.client
            .call(
                "DELETE",
                &[
                    "channels",
                    &target.conversation.channel,
                    "messages",
                    &target.id,
                ],
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
    async fn typing(&self, target: &MessageRef) -> Result<()> {
        self.channel_scope(&target.conversation).await?;
        self.client
            .call(
                "POST",
                &["channels", &target.conversation.channel, "typing"],
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
    async fn history(
        &self,
        key: &ConversationKey,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<HistoryPage> {
        if !(1..=100).contains(&limit) {
            return Err(Error::InvalidInput("Discord history limit"));
        }
        let mut query = vec![("limit", limit.to_string())];
        if let Some(cursor) = cursor {
            provider::decimal(cursor)?;
            query.push(("before", cursor.into()));
        }
        self.channel_scope(key).await?;
        let response = self
            .client
            .call(
                "GET",
                &["channels", &key.channel, "messages"],
                &query,
                None,
                false,
            )
            .await?;
        let rows = response.value.as_array().ok_or(Error::InvalidResponse)?;
        let mut messages = vec![];
        for row in rows {
            if row["channel_id"] != key.channel {
                return Err(Error::Scope);
            }
            messages.push(self.message(row)?);
        }
        let next_cursor = if rows.len() == limit {
            messages.last().map(|message| message.reference.id.clone())
        } else {
            None
        };
        Ok(HistoryPage {
            messages,
            complete: next_cursor.is_none(),
            next_cursor,
            native: true,
        })
    }
}
impl Discord {
    pub async fn remove_reaction(&self, target: &MessageRef, emoji: &str) -> Result<()> {
        if emoji.is_empty() || emoji.len() > 100 {
            return Err(Error::InvalidInput("Discord emoji"));
        }
        self.channel_scope(&target.conversation).await?;
        provider::decimal(&target.id)?;
        self.client
            .call(
                "DELETE",
                &[
                    "channels",
                    &target.conversation.channel,
                    "messages",
                    &target.id,
                    "reactions",
                    emoji,
                    "@me",
                ],
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
}
#[doc=include_str!("../docs/discord.md")]
pub mod guide {}
