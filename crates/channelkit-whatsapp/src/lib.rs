//! WhatsApp Business Cloud API adapter. Applications own persistence and servers.
mod ui;
use channelkit::{
    http::{Request, ReqwestTransport, SharedTransport, validate_api_origin},
    *,
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub const API_VERSION: &str = "v25.0";
#[derive(Clone)]
pub struct WhatsApp {
    installation: String,
    phone: String,
    token: String,
    secret: String,
    verify: String,
    api: String,
    transport: SharedTransport,
}
impl WhatsApp {
    pub fn new(
        installation: impl Into<String>,
        phone: impl Into<String>,
        token: impl Into<String>,
        app_secret: impl Into<String>,
        verify_token: impl Into<String>,
    ) -> Result<Self> {
        let adapter = Self {
            installation: installation.into(),
            phone: phone.into(),
            token: token.into(),
            secret: app_secret.into(),
            verify: verify_token.into(),
            api: format!("https://graph.facebook.com/{API_VERSION}"),
            transport: Arc::new(ReqwestTransport::new()?),
        };
        if adapter.installation.len() > 256
            || adapter.phone.len() > 256
            || !adapter
                .phone
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(Error::InvalidInput(
                "WhatsApp installation or phone identifier",
            ));
        }
        if [
            &adapter.installation,
            &adapter.phone,
            &adapter.token,
            &adapter.secret,
            &adapter.verify,
        ]
        .iter()
        .any(|v| v.is_empty() || v.len() > 4096)
        {
            return Err(Error::InvalidInput("WhatsApp credentials and installation"));
        }
        Ok(adapter)
    }
    pub fn from_env(installation: &str) -> Result<Self> {
        let read = |key| std::env::var(key).map_err(|_| Error::InvalidInput(key));
        Self::new(
            installation,
            read("WHATSAPP_PHONE_NUMBER_ID")?,
            read("WHATSAPP_ACCESS_TOKEN")?,
            read("WHATSAPP_APP_SECRET")?,
            read("WHATSAPP_VERIFY_TOKEN")?,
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
    fn key(&self, user: &str) -> Result<ConversationKey> {
        ConversationKey::new(Provider::Whatsapp, &self.installation, user, None)
    }
    fn recipient(&self, target: &ConversationKey) -> Result<Value> {
        self.check_scope(target)?;
        if target.channel.starts_with("US.") {
            Ok(json!({"recipient":target.channel}))
        } else {
            Ok(json!({"to":target.channel}))
        }
    }
    fn verify(&self, request: &WebhookRequest) -> Result<()> {
        request.validate()?;
        let signature = request
            .header_value("x-hub-signature-256")
            .and_then(|v| v.strip_prefix("sha256="))
            .filter(|v| v.len() == 64)
            .ok_or(Error::Authentication)?;
        let bytes = hex::decode(signature).map_err(|_| Error::Authentication)?;
        let mut mac = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes())
            .map_err(|_| Error::Authentication)?;
        mac.update(&request.body);
        mac.verify_slice(&bytes).map_err(|_| Error::Authentication)
    }
    fn decode(&self, value: Value) -> Result<Ingress> {
        if value["object"] != "whatsapp_business_account" {
            return Err(Error::InvalidInput("WhatsApp envelope"));
        }
        let mut events = Vec::new();
        for entry in value["entry"].as_array().into_iter().flatten() {
            for change in entry["changes"].as_array().into_iter().flatten() {
                let data = &change["value"];
                if data["metadata"]["phone_number_id"].as_str() != Some(&self.phone) {
                    continue;
                }
                for message in data["messages"].as_array().into_iter().flatten() {
                    let id = required(message, "id")?;
                    let sender = message["from"]
                        .as_str()
                        .or_else(|| message["from_user_id"].as_str())
                        .filter(|v| !v.is_empty())
                        .ok_or(Error::InvalidInput("WhatsApp sender"))?;
                    let key = self.key(sender)?;
                    let contact = data["contacts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|c| c["user_id"] == sender || c["wa_id"] == sender);
                    let actor = User {
                        id: sender.into(),
                        display_name: contact
                            .and_then(|c| c["profile"]["name"].as_str())
                            .map(str::to_owned),
                        is_bot: false,
                    };
                    let kind = match message["type"].as_str().unwrap_or_default() {
                        "reaction" => {
                            let emoji = message["reaction"]["emoji"]
                                .as_str()
                                .filter(|v| !v.is_empty())
                                .map(str::to_owned);
                            EventKind::Reaction(ReactionEvent {
                                target: MessageRef {
                                    conversation: key,
                                    id: required(&message["reaction"], "message_id")?.into(),
                                },
                                actor,
                                change: ReactionChange::Set(emoji),
                            })
                        }
                        "interactive" | "button" => {
                            let selection = if message["type"] == "button" {
                                &message["button"]
                            } else if message["interactive"]["type"] == "button_reply" {
                                &message["interactive"]["button_reply"]
                            } else if message["interactive"]["type"] == "list_reply" {
                                &message["interactive"]["list_reply"]
                            } else {
                                continue;
                            };
                            let action = selection["id"]
                                .as_str()
                                .or_else(|| selection["payload"].as_str())
                                .ok_or(Error::InvalidInput("WhatsApp action"))?;
                            EventKind::Action(ActionEvent {
                                conversation: key,
                                actor,
                                id: action.into(),
                                value: selection["title"]
                                    .as_str()
                                    .or_else(|| selection["text"].as_str())
                                    .unwrap_or_default()
                                    .into(),
                                message_id: message["context"]["id"].as_str().map(str::to_owned),
                            })
                        }
                        "system" => {
                            let system = &message["system"];
                            let next = system["new_user_id"]
                                .as_str()
                                .or_else(|| system["new_wa_id"].as_str());
                            if let Some(next) = next {
                                EventKind::Control {
                                    conversation: key,
                                    actor: Some(actor),
                                    action: Control::IdentityChanged {
                                        old: sender.into(),
                                        new: next.into(),
                                    },
                                }
                            } else {
                                continue;
                            }
                        }
                        "text" | "image" | "audio" | "video" | "document" | "sticker" => {
                            let kind = required(message, "type")?;
                            let media = &message[kind];
                            let text = if kind == "text" {
                                message["text"]["body"].as_str().unwrap_or_default()
                            } else {
                                media["caption"].as_str().unwrap_or_default()
                            };
                            let attachments = if kind == "text" {
                                vec![]
                            } else {
                                vec![Attachment {
                                    id: required(media, "id")?.into(),
                                    name: media["filename"].as_str().map(str::to_owned),
                                    media_type: media["mime_type"].as_str().map(str::to_owned),
                                    size: None,
                                }]
                            };
                            if text.is_empty() && attachments.is_empty() {
                                continue;
                            }
                            EventKind::Message(Message {
                                reference: MessageRef {
                                    conversation: key,
                                    id: id.into(),
                                },
                                author: actor,
                                text: text.into(),
                                attachments,
                                direct: true,
                                mentioned: false,
                                reply_to: message["context"]["id"].as_str().map(str::to_owned),
                                timestamp: message["timestamp"]
                                    .as_str()
                                    .and_then(|v| v.parse().ok()),
                            })
                        }
                        _ => continue,
                    };
                    events.push(Event {
                        id: format!("message:{id}"),
                        kind,
                    });
                }
                for status in data["statuses"].as_array().into_iter().flatten() {
                    let state = match status["status"].as_str() {
                        Some("sent") => DeliveryStatus::Sent,
                        Some("delivered") => DeliveryStatus::Delivered,
                        Some("read") => DeliveryStatus::Read,
                        Some("failed") => DeliveryStatus::Failed,
                        _ => continue,
                    };
                    let recipient = status["recipient_user_id"]
                        .as_str()
                        .or_else(|| status["recipient_id"].as_str())
                        .ok_or(Error::InvalidInput("WhatsApp status recipient"))?;
                    let id = required(status, "id")?;
                    let error_code = status["errors"][0]["code"].as_u64().map(|c| c.to_string());
                    events.push(Event {
                        id: format!(
                            "status:{id}:{:?}:{}",
                            state,
                            status["timestamp"].as_str().unwrap_or_default()
                        ),
                        kind: EventKind::Status(StatusEvent {
                            target: MessageRef {
                                conversation: self.key(recipient)?,
                                id: id.into(),
                            },
                            status: state,
                            error_code,
                        }),
                    });
                }
            }
        }
        Ok(Ingress {
            response: WebhookResponse::text("EVENT_RECEIVED"),
            events,
        })
    }
    async fn request(&self, path: &str, payload: Value, side_effect: bool) -> Result<Value> {
        let response = match self
            .transport
            .execute(Request::json(
                format!("{}/{path}", self.api),
                &self.token,
                &payload,
            ))
            .await
        {
            Err(Error::Transport | Error::Capacity(_) | Error::InvalidResponse) if side_effect => {
                return Err(Error::DeliveryUnknown);
            }
            value => value?,
        };
        if let Some(error) = response.rate_limit() {
            return Err(error);
        }
        if response.status >= 500 && side_effect {
            return Err(Error::DeliveryUnknown);
        }
        let value = response.json().map_err(|error| {
            if side_effect {
                Error::DeliveryUnknown
            } else {
                error
            }
        })?;
        if response.status / 100 != 2 || value.get("error").is_some() {
            let code = value["error"]["code"].as_u64().unwrap_or(0).to_string();
            if code == "131047" {
                return Err(Error::ReplyWindowClosed);
            }
            return Err(Error::Rejected { code });
        }
        Ok(value)
    }
    async fn send(&self, target: &ConversationKey, mut payload: Value) -> Result<Receipt> {
        let recipient = self.recipient(target)?;
        for (k, v) in recipient.as_object().unwrap() {
            payload[k] = v.clone();
        }
        payload["messaging_product"] = json!("whatsapp");
        payload["recipient_type"] = json!("individual");
        let response = self
            .request(&format!("{}/messages", self.phone), payload, true)
            .await?;
        let id = response["messages"][0]["id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(Error::DeliveryUnknown)?;
        Ok(Receipt {
            messages: vec![MessageRef {
                conversation: target.clone(),
                id: id.into(),
            }],
            status: DeliveryStatus::Accepted,
        })
    }
    async fn send_content(
        &self,
        target: &ConversationKey,
        content: Content,
        reply_to: Option<&str>,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        content.validate()?;
        let mut messages = Vec::new();
        if matches!(&content, Content::Card(_))
            || matches!(&content, Content::Ui(ui) if ui.interactive())
        {
            let mut payload = render(&content)?;
            if let Some(id) = reply_to {
                payload["context"] = json!({"message_id":id});
            }
            return self.send(target, payload).await;
        }
        for part in split_text(content.text(), 4096)? {
            let mut payload = render(&Content::Text(part))?;
            if let Some(id) = reply_to {
                payload["context"] = json!({"message_id": id});
            }
            let result = self.send(target, payload).await;
            match result {
                Ok(receipt) => messages.extend(receipt.messages),
                Err(error) if !messages.is_empty() => {
                    return Err(Error::PartialDelivery {
                        confirmed: messages,
                        source: Box::new(error),
                    });
                }
                Err(error) => return Err(error),
            }
        }
        Ok(Receipt {
            messages,
            status: DeliveryStatus::Accepted,
        })
    }
    /// The timestamp must come from a trusted inbound event or the host's lookup.
    pub fn check_reply_window(last_inbound: u64, now: u64) -> Result<()> {
        if now < last_inbound || now - last_inbound >= 24 * 60 * 60 {
            Err(Error::ReplyWindowClosed)
        } else {
            Ok(())
        }
    }
    pub async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Self::check_reply_window(source.timestamp.ok_or(Error::ReplyWindowClosed)?, now)?;
        self.check_scope(&source.reference.conversation)?;
        self.send_content(
            &source.reference.conversation,
            content,
            Some(&source.reference.id),
        )
        .await
    }
    pub async fn send_template(
        &self,
        target: &ConversationKey,
        name: &str,
        language: &str,
        components: Value,
    ) -> Result<Receipt> {
        if name.is_empty()
            || name.len() > 512
            || language.is_empty()
            || language.len() > 20
            || !components.is_array()
        {
            return Err(Error::InvalidInput("template arguments"));
        }
        self.send(target,json!({"type":"template","template":{"name":name,"language":{"code":language},"components":components}})).await
    }
    pub async fn send_list(
        &self,
        target: &ConversationKey,
        body: &str,
        button: &str,
        choices: &[Button],
    ) -> Result<Receipt> {
        if body.is_empty()
            || body.chars().count() > 1024
            || button.is_empty()
            || button.chars().count() > 20
            || choices.is_empty()
            || choices.len() > 10
            || choices
                .iter()
                .any(|b| b.label.chars().count() > 24 || b.id.is_empty() || b.id.len() > 200)
        {
            return Err(Error::InvalidInput("WhatsApp list bounds"));
        }
        self.send(target,json!({"type":"interactive","interactive":{"type":"list","body":{"text":body},"action":{"button":button,"sections":[{"rows":choices.iter().map(|c|json!({"id":c.id,"title":c.label})).collect::<Vec<_>>()}]}}})).await
    }
    pub async fn mark_read(&self, target: &MessageRef, typing: bool) -> Result<()> {
        self.check_scope(&target.conversation)?;
        let mut payload =
            json!({"messaging_product":"whatsapp","status":"read","message_id":target.id});
        if typing {
            payload["typing_indicator"] = json!({"type":"text"});
        }
        let response = self
            .request(&format!("{}/messages", self.phone), payload, false)
            .await?;
        if response["success"] != true {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }
    pub async fn send_media(
        &self,
        target: &ConversationKey,
        kind: &str,
        media_id: &str,
        filename: Option<&str>,
    ) -> Result<Receipt> {
        if !matches!(kind, "image" | "audio" | "video" | "document" | "sticker")
            || media_id.is_empty()
        {
            return Err(Error::InvalidInput("media kind or identifier"));
        }
        let mut media = json!({"id":media_id});
        if let Some(name) = filename {
            if kind != "document" || name.len() > 255 {
                return Err(Error::InvalidInput("media filename"));
            }
            media["filename"] = json!(name);
        }
        let mut payload = json!({"type":kind});
        payload[kind] = media;
        self.send(target, payload).await
    }
    pub async fn upload(&self, filename: &str, mime: &str, bytes: &[u8]) -> Result<String> {
        if bytes.is_empty()
            || bytes.len() > 20 * 1024 * 1024
            || filename.is_empty()
            || filename.len() > 255
            || filename.contains(['"', '\r', '\n'])
            || mime.contains(['\r', '\n'])
            || mime.is_empty()
        {
            return Err(Error::InvalidInput("media upload bounds"));
        }
        // Boundary is deterministic and checked against bytes to avoid delimiter ambiguity.
        let boundary = "channelkit_media_v1_boundary";
        if bytes
            .windows(boundary.len())
            .any(|w| w == boundary.as_bytes())
        {
            return Err(Error::InvalidInput("media boundary collision"));
        }
        let mut body=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"messaging_product\"\r\n\r\nwhatsapp\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"type\"\r\n\r\n{mime}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n").into_bytes();
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let response = self
            .transport
            .execute(Request {
                method: "POST".into(),
                url: format!("{}/{}/media", self.api, self.phone),
                headers: std::collections::BTreeMap::from([
                    ("authorization".into(), format!("Bearer {}", self.token)),
                    (
                        "content-type".into(),
                        format!("multipart/form-data; boundary={boundary}"),
                    ),
                ]),
                body,
                max_response_bytes: 1024 * 1024,
            })
            .await?;
        if let Some(error) = response.rate_limit() {
            return Err(error);
        }
        if response.status / 100 != 2 {
            return Err(Error::Rejected {
                code: "media_upload_failed".into(),
            });
        }
        Ok(required(&response.json()?, "id")?.into())
    }
    pub async fn download(&self, attachment: &Attachment, max_bytes: usize) -> Result<Vec<u8>> {
        if max_bytes == 0 || max_bytes > 20 * 1024 * 1024 {
            return Err(Error::InvalidInput("media download bounds"));
        }
        if attachment.id.is_empty()
            || !attachment
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(Error::InvalidInput("media identifier"));
        }
        let metadata = self
            .transport
            .execute(Request {
                method: "GET".into(),
                url: format!("{}/{}", self.api, attachment.id),
                headers: std::collections::BTreeMap::from([(
                    "authorization".into(),
                    format!("Bearer {}", self.token),
                )]),
                body: vec![],
                max_response_bytes: 1024 * 1024,
            })
            .await?;
        if metadata.status / 100 != 2 {
            return Err(Error::Rejected {
                code: "media_unavailable".into(),
            });
        }
        let value = metadata.json()?;
        let url = required(&value, "url")?;
        validate_media_url(url, &self.api)?;
        let response = self
            .transport
            .execute(Request {
                method: "GET".into(),
                url: url.into(),
                headers: std::collections::BTreeMap::from([(
                    "authorization".into(),
                    format!("Bearer {}", self.token),
                )]),
                body: vec![],
                max_response_bytes: max_bytes,
            })
            .await?;
        if response.status / 100 != 2 {
            return Err(Error::Rejected {
                code: "media_unavailable".into(),
            });
        }
        Ok(response.body)
    }
}
fn validate_media_url(value: &str, origin: &str) -> Result<()> {
    let url = url::Url::parse(value).map_err(|_| Error::InvalidResponse)?;
    let api = url::Url::parse(origin).map_err(|_| Error::InvalidInput("API origin"))?;
    let host = url.host_str().ok_or(Error::InvalidResponse)?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(Error::InvalidResponse);
    }
    let same = url.origin() == api.origin();
    let cdn = (host == "fbcdn.net"
        || host.ends_with(".fbcdn.net")
        || host == "fbsbx.com"
        || host.ends_with(".fbsbx.com"))
        && url.scheme() == "https"
        && url.port_or_known_default() == Some(443);
    if !same && !cdn {
        return Err(Error::InvalidResponse);
    }
    Ok(())
}
fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or(Error::InvalidInput("WhatsApp event field"))
}
fn render(content: &Content) -> Result<Value> {
    content.validate()?;
    match content {
        Content::Ui(ui) if ui.interactive() => ui::render(ui),
        Content::Text(text)
        | Content::Markdown(text)
        | Content::Ui(channelkit::Ui { fallback: text, .. }) => {
            if text.chars().count() > 4096 {
                return Err(Error::InvalidInput("WhatsApp single message length"));
            }
            Ok(json!({"type":"text","text":{"body":text,"preview_url":false}}))
        }
        Content::Card(card) => {
            if card.title.chars().count() > 60
                || card.body.chars().count() > 1024
                || card.actions.is_empty()
                || card.actions.len() > 3
                || card.actions.iter().any(|a| a.label.chars().count() > 20)
            {
                return Err(Error::InvalidInput("WhatsApp card bounds"));
            }
            Ok(
                json!({"type":"interactive","interactive":{"type":"button","header":{"type":"text","text":card.title},"body":{"text":card.body},"action":{"buttons":card.actions.iter().map(|b|json!({"type":"reply","reply":{"id":b.id,"title":b.label}})).collect::<Vec<_>>()}}}),
            )
        }
    }
}
#[channelkit::async_trait]
impl Adapter for WhatsApp {
    fn plan_ui(&self, ui: &Ui) -> Result<UiPlan> {
        ui.validate()?;
        if !ui.interactive() {
            return UiPlan::new(ui, |_| UiSupport::TextFallback);
        }
        ui::render(ui)?;
        UiPlan::new(ui, |b| match b {
            UiBlock::Select { .. } => UiSupport::Native,
            UiBlock::Actions(a) if a.iter().all(|b| b.url.is_none()) => UiSupport::Native,
            UiBlock::Actions(_) => UiSupport::Emulated,
            _ => UiSupport::TextFallback,
        })
    }

    fn provider(&self) -> Provider {
        Provider::Whatsapp
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Native,
            edit: Support::Unsupported,
            delete: Support::Unsupported,
            history: Support::Unsupported,
            streaming: Support::Emulated,
            typing: Support::Conditional,
            media: Support::Native,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        request.validate()?;
        if request.method == "GET" {
            let token = request
                .query
                .get("hub.verify_token")
                .ok_or(Error::Authentication)?;
            let mut expected = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes())
                .map_err(|_| Error::Authentication)?;
            expected.update(self.verify.as_bytes());
            let digest = expected.finalize().into_bytes();
            let mut actual = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes())
                .map_err(|_| Error::Authentication)?;
            actual.update(token.as_bytes());
            actual
                .verify_slice(&digest)
                .map_err(|_| Error::Authentication)?;
            if request.query.get("hub.mode").map(String::as_str) != Some("subscribe") {
                return Err(Error::Authentication);
            }
            let challenge = request
                .query
                .get("hub.challenge")
                .filter(|v| v.len() <= 1024)
                .ok_or(Error::InvalidInput("verification challenge"))?;
            return Ok(Ingress {
                response: WebhookResponse::text(challenge),
                events: vec![],
            });
        }
        if request.method != "POST" {
            return Err(Error::InvalidInput("WhatsApp webhook method"));
        }
        self.verify(request)?;
        self.decode(
            serde_json::from_slice(&request.body)
                .map_err(|_| Error::InvalidInput("WhatsApp webhook JSON"))?,
        )
    }
    async fn post(&self, target: &ConversationKey, content: Content) -> Result<Receipt> {
        self.send_content(target, content, None).await
    }

    async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        WhatsApp::reply(self, source, content).await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()> {
        self.check_scope(&target.conversation)?;
        let emoji = emoji.unwrap_or_default();
        if emoji.len() > 64 {
            return Err(Error::InvalidInput("reaction emoji"));
        }
        self.send(
            &target.conversation,
            json!({"type":"reaction","reaction":{"message_id":target.id,"emoji":emoji}}),
        )
        .await?;
        Ok(())
    }
    async fn typing(&self, target: &MessageRef) -> Result<()> {
        self.mark_read(target, true).await
    }
}

#[doc = include_str!("../docs/whatsapp.md")]
pub mod guide {}
