//! Microsoft Teams Bot Connector activities with mandatory RS256 authentication.
use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
mod ui;
use channelkit::{
    http::{
        Request, SharedTransport,
        provider::{self, Authorization, JsonClient, TokenProvider},
    },
    *,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const MAX_SIGNING_KEYS_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone)]
struct SigningKey {
    kid: String,
    n: Vec<u8>,
    e: Vec<u8>,
    endorsed: bool,
}
/// Public keys retrieved from Microsoft's pinned Bot Connector JWKS endpoint.
#[derive(Clone)]
pub struct SigningKeys {
    keys: Vec<SigningKey>,
    loaded_at: u64,
}
impl SigningKeys {
    /// Only supply a trusted Microsoft JWKS document, never request-provided keys.
    pub fn from_trusted_json(bytes: &[u8], loaded_at: u64) -> Result<Self> {
        if bytes.len() > MAX_SIGNING_KEYS_BYTES {
            return Err(Error::Capacity("Teams signing keys"));
        }
        let value: Value =
            serde_json::from_slice(bytes).map_err(|_| Error::InvalidInput("Teams signing keys"))?;
        let rows = value["keys"]
            .as_array()
            .filter(|rows| !rows.is_empty() && rows.len() <= 512)
            .ok_or(Error::InvalidInput("Teams signing keys"))?;
        let mut keys = vec![];
        for row in rows {
            if row["kty"] != "RSA"
                || row.get("alg").is_some_and(|v| v != "RS256")
                || row.get("use").is_some_and(|v| v != "sig")
            {
                continue;
            }
            let decode = |field| {
                BASE64_URL_SAFE_NO_PAD
                    .decode(provider::required(row, field)?)
                    .map_err(|_| Error::InvalidInput("Teams RSA component"))
            };
            let n = decode("n")?;
            let e = decode("e")?;
            if !(256..=1024).contains(&n.len()) || e.is_empty() || e.len() > 8 {
                return Err(Error::InvalidInput("Teams RSA size"));
            }
            keys.push(SigningKey {
                kid: provider::identifier(&row["kid"])?,
                n,
                e,
                endorsed: row["endorsements"]
                    .as_array()
                    .is_some_and(|values| values.iter().any(|v| v == "msteams")),
            });
        }
        if keys.is_empty() {
            return Err(Error::InvalidInput("Teams RSA signing keys"));
        }
        Ok(Self { keys, loaded_at })
    }
    /// No authorization header, redirects, discovery URL from input, or background refresh.
    pub async fn fetch(transport: SharedTransport) -> Result<Self> {
        let response = transport
            .execute(Request {
                method: "GET".into(),
                url: "https://login.botframework.com/v1/.well-known/keys".into(),
                headers: BTreeMap::new(),
                body: vec![],
                max_response_bytes: MAX_SIGNING_KEYS_BYTES,
            })
            .await?;
        if response.status != 200 {
            return Err(Error::Rejected {
                code: "teams_jwks".into(),
            });
        }
        Self::from_trusted_json(&response.body, provider::unix_now())
    }
}
#[derive(Clone)]
pub struct Teams {
    installation: String,
    app: String,
    tenant: String,
    service: String,
    keys: SigningKeys,
    client: JsonClient,
    clock: provider::Clock,
}
impl Teams {
    /// Pin the trusted connector service URL obtained during app provisioning.
    pub fn new(
        installation: impl Into<String>,
        app: impl Into<String>,
        tenant: impl Into<String>,
        service: &str,
        token: impl Into<String>,
        keys: SigningKeys,
    ) -> Result<Self> {
        let adapter = Self {
            installation: installation.into(),
            app: app.into(),
            tenant: tenant.into(),
            service: service.into(),
            keys,
            client: JsonClient::new(service, token, Authorization::Bearer)?,
            clock: Arc::new(provider::unix_now),
        };
        provider::validate_secret(&adapter.app)?;
        provider::validate_secret(&adapter.tenant)?;
        adapter.key("validate")?;
        Ok(adapter)
    }
    pub fn transport(mut self, transport: SharedTransport) -> Self {
        self.client = self.client.transport(transport);
        self
    }
    pub fn token_provider(mut self, token: Arc<dyn TokenProvider>) -> Self {
        self.client = self.client.token_provider(token);
        self
    }
    pub fn signing_keys(mut self, keys: SigningKeys) -> Self {
        self.keys = keys;
        self
    }
    pub fn clock(mut self, clock: provider::Clock) -> Self {
        self.clock = clock;
        self
    }
    fn key(&self, conversation: &str) -> Result<ConversationKey> {
        ConversationKey::new(Provider::Teams, &self.installation, conversation, None)
    }
    fn target(&self, key: &ConversationKey) -> Result<()> {
        self.check_scope(key)?;
        if key.thread.is_some() {
            return Err(Error::InvalidInput("Teams uses native conversation IDs"));
        }
        Ok(())
    }
    fn authenticate(&self, request: &WebhookRequest, body: &Value) -> Result<()> {
        let now = (self.clock)();
        if self.keys.loaded_at > now || now - self.keys.loaded_at >= 86400 {
            return Err(Error::Authentication);
        }
        let token = request
            .header_value("authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|v| v.len() <= 16384)
            .ok_or(Error::Authentication)?;
        let parts = token.split('.').collect::<Vec<_>>();
        if parts.len() != 3 {
            return Err(Error::Authentication);
        }
        let decode = |part: &str| {
            BASE64_URL_SAFE_NO_PAD
                .decode(part)
                .map_err(|_| Error::Authentication)
        };
        let header: Value =
            serde_json::from_slice(&decode(parts[0])?).map_err(|_| Error::Authentication)?;
        if header["alg"] != "RS256" || header.get("crit").is_some() {
            return Err(Error::Authentication);
        }
        let key = self
            .keys
            .keys
            .iter()
            .find(|key| header["kid"] == key.kid && key.endorsed)
            .ok_or(Error::Authentication)?;
        let signed = format!("{}.{}", parts[0], parts[1]);
        RsaPublicKeyComponents {
            n: &key.n,
            e: &key.e,
        }
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            signed.as_bytes(),
            &decode(parts[2])?,
        )
        .map_err(|_| Error::Authentication)?;
        let claims: Value =
            serde_json::from_slice(&decode(parts[1])?).map_err(|_| Error::Authentication)?;
        let exp = claims["exp"].as_u64().ok_or(Error::Authentication)?;
        let nbf = claims["nbf"].as_u64().ok_or(Error::Authentication)?;
        if claims["iss"] != "https://api.botframework.com"
            || claims["aud"] != self.app
            || exp.saturating_add(300) <= now
            || nbf > now.saturating_add(300)
            || exp <= nbf
            || claims["serviceurl"] != self.service && claims["serviceUrl"] != self.service
        {
            return Err(Error::Authentication);
        }
        if body["serviceUrl"] != self.service
            || body["channelId"] != "msteams"
            || body["channelData"]["tenant"]["id"] != self.tenant
        {
            return Err(Error::Scope);
        }
        Ok(())
    }
    async fn reaction(&self, target: &MessageRef, emoji: &str, method: &str) -> Result<()> {
        self.target(&target.conversation)?;
        let native = match emoji {
            "👍" | "thumbsup" | "+1" => "like",
            "❤️" | "❤" => "heart",
            other => other,
        };
        if native.is_empty() || native.len() > 100 || native.chars().any(char::is_control) {
            return Err(Error::InvalidInput("Teams reaction"));
        }
        self.client
            .call(
                method,
                &[
                    "v3",
                    "conversations",
                    &target.conversation.channel,
                    "activities",
                    &target.id,
                    "reactions",
                    native,
                ],
                &[],
                None,
                true,
            )
            .await?;
        Ok(())
    }
    pub async fn remove_reaction(&self, target: &MessageRef, emoji: &str) -> Result<()> {
        self.reaction(target, emoji, "DELETE").await
    }
    async fn send(
        &self,
        key: &ConversationKey,
        content: Content,
        reply: Option<&str>,
    ) -> Result<Receipt> {
        self.target(key)?;
        let body = payload(content)?;
        let mut path = vec!["v3", "conversations", &key.channel, "activities"];
        if let Some(id) = reply {
            if id.is_empty() {
                return Err(Error::InvalidInput("Teams activity ID"));
            }
            path.push(id);
        }
        let response = self
            .client
            .call("POST", &path, &[], Some(body), true)
            .await?;
        provider::receipt(key, &response.value["id"])
    }
}
fn payload(content: Content) -> Result<Value> {
    content.validate()?;
    Ok(match content {
        Content::Ui(ui) => ui::render(&ui)?,
        Content::Text(text) | Content::Markdown(text) => {
            json!({"type":"message","text":text,"textFormat":"markdown"})
        }
        Content::Card(card) => {
            json!({"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","content":{"type":"AdaptiveCard","version":"1.4","body":[{"type":"TextBlock","text":card.title,"weight":"Bolder","wrap":true},{"type":"TextBlock","text":card.body,"wrap":true}],"actions":card.actions.iter().map(|action|json!({"type":"Action.Submit","title":action.label,"data":{"action_id":action.id}})).collect::<Vec<_>>()}}]})
        }
    })
}
#[async_trait]
impl Adapter for Teams {
    fn plan_ui(&self, ui: &Ui) -> Result<UiPlan> {
        ui.validate()?;
        ui::render(ui)?;
        UiPlan::new(ui, |b| {
            if matches!(
                b,
                UiBlock::Actions(_)
                    | UiBlock::Select { .. }
                    | UiBlock::Form { .. }
                    | UiBlock::Heading(_)
                    | UiBlock::Fields(_)
                    | UiBlock::Image { .. }
                    | UiBlock::Text(_)
            ) {
                UiSupport::Native
            } else {
                UiSupport::Emulated
            }
        })
    }

    fn provider(&self) -> Provider {
        Provider::Teams
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Conditional,
            edit: Support::Native,
            delete: Support::Native,
            history: Support::Unsupported,
            streaming: Support::Emulated,
            typing: Support::Native,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        let body = provider::json_webhook(request)?;
        self.authenticate(request, &body)?;
        let key = self.key(provider::required(&body["conversation"], "id")?)?;
        let id = provider::identifier(&body["id"])?;
        let user_id = provider::identifier(&body["from"]["id"])?;
        let actor = User {
            id: user_id.clone(),
            display_name: body["from"]["name"].as_str().map(Into::into),
            is_bot: user_id == self.app || user_id == format!("28:{}", self.app),
        };
        if body["type"] == "messageReaction" {
            let mut events = vec![];
            if !actor.is_bot {
                let target = MessageRef {
                    conversation: key,
                    id: provider::identifier(&body["replyToId"])?,
                };
                for (field, added) in [("reactionsAdded", true), ("reactionsRemoved", false)] {
                    if let Some(rows) = body[field].as_array() {
                        for (index, row) in rows.iter().enumerate() {
                            let native = provider::required(row, "type")?;
                            let emoji = match native {
                                "like" => "👍",
                                "heart" => "❤️",
                                other => other,
                            }
                            .to_owned();
                            events.push(Event {
                                id: format!(
                                    "teams:{}:{field}:{index}",
                                    BASE64_URL_SAFE_NO_PAD.encode(
                                        aws_lc_rs::digest::digest(
                                            &aws_lc_rs::digest::SHA256,
                                            &request.body
                                        )
                                        .as_ref()
                                    )
                                ),
                                kind: EventKind::Reaction(ReactionEvent {
                                    target: target.clone(),
                                    actor: actor.clone(),
                                    change: if added {
                                        ReactionChange::Added(emoji)
                                    } else {
                                        ReactionChange::Removed(emoji)
                                    },
                                }),
                            });
                        }
                    }
                }
            }
            return Ok(Ingress {
                response: WebhookResponse::json(json!({})),
                events,
            });
        }
        let kind = if actor.is_bot {
            None
        } else {
            match body["type"].as_str().unwrap_or_default() {
                "message" | "invoke"
                    if body["value"]["action_id"].is_string()
                        || body["value"]["action"]["data"]["action_id"].is_string() =>
                {
                    let action = body["value"]["action_id"]
                        .as_str()
                        .or_else(|| body["value"]["action"]["data"]["action_id"].as_str())
                        .ok_or(Error::InvalidInput("Teams action"))?;
                    Some(EventKind::Action(ActionEvent {
                        conversation: key,
                        actor,
                        id: action.into(),
                        value: ui::selection(&body["value"], action)?,
                        message_id: body["replyToId"].as_str().map(Into::into),
                    }))
                }
                "message" | "messageUpdate" => {
                    let message = Message {
                        reference: MessageRef {
                            conversation: key,
                            id: id.clone(),
                        },
                        author: actor,
                        text: body["text"].as_str().unwrap_or_default().into(),
                        attachments: vec![],
                        direct: body["conversation"]["conversationType"] == "personal",
                        mentioned: body["entities"].as_array().is_some_and(|rows| {
                            rows.iter().any(|entity| {
                                entity["type"] == "mention"
                                    && (entity["mentioned"]["id"] == self.app
                                        || entity["mentioned"]["id"] == format!("28:{}", self.app))
                            })
                        }),
                        reply_to: body["replyToId"].as_str().map(Into::into),
                        timestamp: None,
                    };
                    Some(if body["type"] == "messageUpdate" {
                        EventKind::Updated(message)
                    } else {
                        EventKind::Message(message)
                    })
                }
                "messageDelete" => Some(EventKind::Deleted(MessageRef {
                    conversation: key,
                    id: body["replyToId"].as_str().unwrap_or(&id).into(),
                })),
                _ => None,
            }
        };
        let events = kind
            .into_iter()
            .map(|kind| Event {
                id: format!(
                    "teams:{}",
                    BASE64_URL_SAFE_NO_PAD.encode(
                        aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &request.body)
                            .as_ref()
                    )
                ),
                kind,
            })
            .collect();
        Ok(Ingress {
            response: WebhookResponse::json(if body["type"] == "invoke" {
                json!({"statusCode":200})
            } else {
                json!({})
            }),
            events,
        })
    }
    async fn post(&self, key: &ConversationKey, content: Content) -> Result<Receipt> {
        self.send(key, content, None).await
    }
    async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        self.send(
            &source.reference.conversation,
            content,
            Some(&source.reference.id),
        )
        .await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        self.reaction(
            target,
            emoji.ok_or(Error::Unsupported(
                "remove Teams reaction by its original type",
            ))?,
            "PUT",
        )
        .await
    }
    async fn edit(&self, target: &MessageRef, content: Content) -> Result<()> {
        self.target(&target.conversation)?;
        let body = payload(content)?;
        self.client
            .call(
                "PUT",
                &[
                    "v3",
                    "conversations",
                    &target.conversation.channel,
                    "activities",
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
        self.target(&target.conversation)?;
        self.client
            .call(
                "DELETE",
                &[
                    "v3",
                    "conversations",
                    &target.conversation.channel,
                    "activities",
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
        self.target(&target.conversation)?;
        self.client
            .call(
                "POST",
                &[
                    "v3",
                    "conversations",
                    &target.conversation.channel,
                    "activities",
                ],
                &[],
                Some(json!({"type":"typing"})),
                true,
            )
            .await?;
        Ok(())
    }
}
#[doc=include_str!("../docs/teams.md")]
pub mod guide {}
