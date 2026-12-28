//! Host-authenticated web conversations and bounded SSE output. No HTTP server or DB.
use channelkit::http::provider;
use channelkit::*;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

/// Obtained from the host's authenticated session and conversation authorization.
#[derive(Clone)]
pub struct WebIdentity {
    pub user: String,
    pub conversation: String,
}
pub trait Authenticator: Send + Sync {
    /// Must check both the user session and access to this exact conversation.
    fn authenticate(&self, request: &WebhookRequest) -> Result<WebIdentity>;
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum OutputKind {
    Start,
    Delta(String),
    Ui(Ui),
    Finish,
    Error,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Output {
    pub message: MessageRef,
    pub kind: OutputKind,
}
#[async_trait]
pub trait Sink: Send + Sync {
    /// Route by authenticated owner AND conversation, preserve order, and apply backpressure.
    async fn emit(&self, output: Output) -> Result<()>;
}
#[derive(Clone, Copy)]
pub enum Protocol {
    AiSdk,
    AgUi,
}
/// Encode a single SSE event. The host sends the protocol headers, final `[DONE]`, and closes.
impl Protocol {
    pub fn encode(self, output: &Output) -> String {
        let id = &output.message.id;
        let value = match (self, &output.kind) {
            (Self::AiSdk, OutputKind::Ui(ui)) => {
                json!({"type":"data-channelkit","id":id,"data":{"version":"1","ui":ui}})
            }
            (Self::AgUi, OutputKind::Ui(ui)) => {
                json!({"type":"CUSTOM","name":"channelkit.ui","value":{"version":"1","messageId":id,"ui":ui}})
            }
            (Self::AiSdk, OutputKind::Start) => json!({"type":"start","messageId":id}),
            (Self::AiSdk, OutputKind::Delta(delta)) => {
                json!({"type":"text-delta","id":id,"delta":delta})
            }
            (Self::AiSdk, OutputKind::Finish) => json!({"type":"finish"}),
            (Self::AiSdk, OutputKind::Error) => {
                json!({"type":"error","errorText":"Message generation failed"})
            }
            (Self::AgUi, OutputKind::Start) => {
                json!({"type":"TEXT_MESSAGE_START","messageId":id,"role":"assistant"})
            }
            (Self::AgUi, OutputKind::Delta(delta)) => {
                json!({"type":"TEXT_MESSAGE_CONTENT","messageId":id,"delta":delta})
            }
            (Self::AgUi, OutputKind::Finish) => json!({"type":"TEXT_MESSAGE_END","messageId":id}),
            (Self::AgUi, OutputKind::Error) => {
                json!({"type":"RUN_ERROR","message":"Message generation failed","code":"channelkit"})
            }
        };
        // Run lifecycle belongs to the host: a run can emit several messages/tool calls.
        match (self, &output.kind) {
            (Self::AiSdk, OutputKind::Start) => format!(
                "data: {value}\n\ndata: {}\n\n",
                json!({"type":"text-start","id":id})
            ),
            (Self::AiSdk, OutputKind::Finish) => format!(
                "data: {}\n\ndata: {value}\n\n",
                json!({"type":"text-end","id":id})
            ),
            _ => format!("data: {value}\n\n"),
        }
    }
}
#[derive(Clone)]
pub struct Web {
    installation: String,
    auth: Arc<dyn Authenticator>,
    sink: Arc<dyn Sink>,
    structured: bool,
}
impl Web {
    pub fn new(
        installation: impl Into<String>,
        auth: Arc<dyn Authenticator>,
        sink: Arc<dyn Sink>,
    ) -> Result<Self> {
        let adapter = Self {
            installation: installation.into(),
            auth,
            sink,
            structured: false,
        };
        ConversationKey::new(Provider::Web, &adapter.installation, "validate", None)?;
        Ok(adapter)
    }
    /// Opt in only when the sink and client implement channelkit.ui events.
    pub fn with_ui(mut self) -> Self {
        self.structured = true;
        self
    }
    /// Emit another complete snapshot with the same data-part ID. The host serializes updates.
    pub async fn update_ui(&self, message: &MessageRef, ui: Ui) -> Result<()> {
        self.scope(&message.conversation)?;
        if !self.structured {
            return Err(Error::Unsupported("Web structured UI"));
        }
        if message.id.is_empty() {
            return Err(Error::InvalidInput("Web message ID"));
        }
        ui.validate()?;
        self.sink
            .emit(Output {
                message: message.clone(),
                kind: OutputKind::Ui(ui),
            })
            .await
            .map_err(|_| Error::DeliveryUnknown)
    }
    fn scope(&self, key: &ConversationKey) -> Result<()> {
        self.check_scope(key)?;
        if key.thread.is_none() {
            return Err(Error::InvalidInput("web conversation"));
        }
        Ok(())
    }
}
#[async_trait]
impl Adapter for Web {
    fn plan_ui(&self, ui: &Ui) -> Result<UiPlan> {
        UiPlan::new(ui, |_| {
            if self.structured {
                UiSupport::Native
            } else {
                UiSupport::TextFallback
            }
        })
    }
    fn provider(&self) -> Provider {
        Provider::Web
    }
    fn installation(&self) -> &str {
        &self.installation
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            reactions: Support::Unsupported,
            edit: Support::Unsupported,
            delete: Support::Unsupported,
            history: Support::Unsupported,
            streaming: Support::Native,
            typing: Support::Unsupported,
            media: Support::Unsupported,
        }
    }
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress> {
        request.validate()?;
        let identity = self.auth.authenticate(request)?;
        let body = provider::json_webhook(request)?;
        let conversation = body["threadId"]
            .as_str()
            .or_else(|| body["id"].as_str())
            .ok_or(Error::InvalidInput("web conversation"))?;
        if identity.conversation != conversation {
            return Err(Error::Scope);
        }
        let key = ConversationKey::new(
            Provider::Web,
            &self.installation,
            &identity.user,
            Some(identity.conversation.clone()),
        )?;
        let event_scope = format!(
            "{}:{}:{}:{}",
            identity.user.len(),
            identity.user,
            conversation.len(),
            conversation
        );
        let actor = User {
            id: identity.user,
            display_name: None,
            is_bot: false,
        };
        let (event_id, kind) = if body["type"] == "action" {
            let id = provider::identifier(&body["eventId"])?;
            let action = ActionEvent {
                conversation: key,
                actor,
                id: provider::identifier(&body["actionId"])?,
                value: body["value"].as_str().unwrap_or_default().into(),
                message_id: Some(provider::identifier(&body["messageId"])?),
            };
            (id, EventKind::Action(action))
        } else {
            let message = body["messages"]
                .as_array()
                .and_then(|v| v.last())
                .ok_or(Error::InvalidInput("web user message"))?;
            if message["role"] != "user" {
                return Err(Error::InvalidInput("web user role"));
            }
            let id = provider::identifier(&message["id"])?;
            let text = if let Some(content) = message["content"].as_str() {
                content.into()
            } else {
                let parts = message["parts"]
                    .as_array()
                    .ok_or(Error::InvalidInput("web text parts"))?;
                if parts.iter().any(|part| part["type"] != "text") {
                    return Err(Error::Unsupported("web input parts"));
                }
                parts
                    .iter()
                    .map(|part| provider::required(part, "text"))
                    .collect::<Result<Vec<_>>>()?
                    .join("\n")
            };
            Content::Text(text.clone()).validate()?;
            (
                id.clone(),
                EventKind::Message(Message {
                    reference: MessageRef {
                        conversation: key,
                        id,
                    },
                    author: actor,
                    text,
                    attachments: vec![],
                    direct: true,
                    mentioned: false,
                    reply_to: None,
                    timestamp: None,
                }),
            )
        };
        Ok(Ingress {
            response: WebhookResponse::json(json!({})),
            events: vec![Event {
                id: format!("web:{event_scope}:{event_id}"),
                kind,
            }],
        })
    }
    async fn post(&self, key: &ConversationKey, content: Content) -> Result<Receipt> {
        if self.structured
            && let Content::Ui(ui) = content
        {
            self.scope(key)?;
            ui.validate()?;
            let reference = message_ref(key)?;
            self.update_ui(&reference, ui).await?;
            return Ok(Receipt {
                messages: vec![reference],
                status: DeliveryStatus::Accepted,
            });
        }
        let text = provider::text(content)?;
        self.stream(
            key,
            Box::pin(futures_util::stream::iter([Ok(text)])),
            CancellationToken::new(),
        )
        .await
    }
    async fn stream(
        &self,
        key: &ConversationKey,
        source: TextStream,
        cancel: CancellationToken,
    ) -> Result<Receipt> {
        self.scope(key)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let reference = message_ref(key)?;
        self.sink
            .emit(Output {
                message: reference.clone(),
                kind: OutputKind::Start,
            })
            .await
            .map_err(|_| Error::DeliveryUnknown)?;
        let mut source = bounded_stream(source, cancel);
        let result = async {
            while let Some(delta) = source.next().await {
                self.sink
                    .emit(Output {
                        message: reference.clone(),
                        kind: OutputKind::Delta(delta?),
                    })
                    .await?;
            }
            self.sink
                .emit(Output {
                    message: reference.clone(),
                    kind: OutputKind::Finish,
                })
                .await
        }
        .await;
        if let Err(error) = result {
            let _ = self
                .sink
                .emit(Output {
                    message: reference.clone(),
                    kind: OutputKind::Error,
                })
                .await;
            return Err(Error::PartialDelivery {
                confirmed: vec![reference],
                source: Box::new(error),
            });
        }
        Ok(Receipt {
            messages: vec![reference],
            status: DeliveryStatus::Accepted,
        })
    }
    async fn react(&self, _target: &MessageRef, _emoji: Option<&str>) -> Result<()> {
        Err(Error::Unsupported("web reactions"))
    }
}
#[doc=include_str!("../docs/web.md")]
pub mod guide {}

fn message_ref(key: &ConversationKey) -> Result<MessageRef> {
    let mut bytes = [0u8; 16];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| Error::Transport)?;
    let id = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let reference = MessageRef {
        conversation: key.clone(),
        id,
    };
    Ok(reference)
}
