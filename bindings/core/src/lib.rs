//! A bounded, credential-redacting JSON boundary shared by the native bindings.
use channelkit::*;
use channelkit_slack::Slack;
use channelkit_whatsapp::WhatsApp;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;

// THREAT[TM-BINDING-001]: deserialize bounded input without exposing payloads in errors.
fn parse<T: DeserializeOwned>(input: &str) -> Result<T> {
    if input.len() > MAX_JSON_BYTES {
        return Err(Error::Capacity("binding input"));
    }
    serde_json::from_str(input).map_err(|_| Error::InvalidInput("binding JSON"))
}

#[derive(Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case", deny_unknown_fields)]
enum Config {
    Slack {
        installation: String,
        team_id: String,
        token: String,
        signing_secret: String,
        api_origin: Option<String>,
    },
    Whatsapp {
        installation: String,
        phone_number_id: String,
        token: String,
        app_secret: String,
        verify_token: String,
        api_origin: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestMetadata {
    method: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    query: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    PlanUi {
        document: UiDocument,
    },
    PostUi {
        target: ConversationKey,
        document: UiDocument,
        policy: UiPolicy,
    },
    Post {
        target: ConversationKey,
        content: Content,
    },
    Reply {
        source: Message,
        content: Content,
    },
    React {
        target: MessageRef,
        emoji: Option<String>,
    },
    Edit {
        target: MessageRef,
        content: Content,
    },
    Delete {
        target: MessageRef,
    },
    History {
        target: ConversationKey,
        cursor: Option<String>,
        limit: usize,
    },
    Typing {
        target: MessageRef,
    },
    Template {
        target: ConversationKey,
        name: String,
        language: String,
        components: Value,
    },
}

/// Secrets remain inside the existing Rust adapters, never in Debug or a language object.
#[derive(Clone)]
pub enum NativeAdapter {
    Slack(Arc<Slack>),
    Whatsapp(Arc<WhatsApp>),
}
impl NativeAdapter {
    pub fn new(config: &str) -> Result<Self> {
        match parse(config)? {
            Config::Slack {
                installation,
                team_id,
                token,
                signing_secret,
                api_origin,
            } => {
                let mut adapter = Slack::new(installation, team_id, token, signing_secret)?;
                if let Some(origin) = api_origin {
                    adapter = adapter.api_origin(&origin)?;
                }
                Ok(Self::Slack(Arc::new(adapter)))
            }
            Config::Whatsapp {
                installation,
                phone_number_id,
                token,
                app_secret,
                verify_token,
                api_origin,
            } => {
                let mut adapter = WhatsApp::new(
                    installation,
                    phone_number_id,
                    token,
                    app_secret,
                    verify_token,
                )?;
                if let Some(origin) = api_origin {
                    adapter = adapter.api_origin(&origin)?;
                }
                Ok(Self::Whatsapp(Arc::new(adapter)))
            }
        }
    }
    fn adapter(&self) -> &dyn Adapter {
        match self {
            Self::Slack(adapter) => adapter.as_ref(),
            Self::Whatsapp(adapter) => adapter.as_ref(),
        }
    }
    pub fn metadata(&self) -> Value {
        let adapter = self.adapter();
        json!({"provider": adapter.provider(), "installation": adapter.installation(),
               "capabilities": adapter.capabilities()})
    }
    pub fn receive(&self, body: &[u8], metadata: &str) -> Result<Value> {
        if body.len() > MAX_WEBHOOK_BYTES {
            return Err(Error::Capacity("webhook body"));
        }
        let metadata: RequestMetadata = parse(metadata)?;
        let ingress = self.adapter().receive(&WebhookRequest {
            method: metadata.method,
            headers: metadata.headers,
            query: metadata.query,
            body: body.to_vec(),
        })?;
        Ok(json!({"response": {"status": ingress.response.status,
                              "content_type": ingress.response.content_type,
                              "body": ingress.response.body}, "events": ingress.events}))
    }
    pub async fn call(&self, operation: &str) -> Result<Value> {
        let adapter = self.adapter();
        match parse(operation)? {
            Operation::PlanUi { document } => Ok(json!(adapter.plan_ui(&document.render()?)?)),
            Operation::PostUi {
                target,
                document,
                policy,
            } => Ok(json!(
                adapter
                    .post_ui_with_policy(&target, document.render()?, policy)
                    .await?
            )),
            Operation::Post { target, content } => Ok(json!(adapter.post(&target, content).await?)),
            Operation::Reply { source, content } => {
                Ok(json!(adapter.reply(&source, content).await?))
            }
            Operation::React { target, emoji } => {
                adapter.react(&target, emoji.as_deref()).await?;
                Ok(Value::Null)
            }
            Operation::Edit { target, content } => {
                adapter.edit(&target, content).await?;
                Ok(Value::Null)
            }
            Operation::Delete { target } => {
                adapter.delete(&target).await?;
                Ok(Value::Null)
            }
            Operation::History {
                target,
                cursor,
                limit,
            } => Ok(json!(
                adapter.history(&target, cursor.as_deref(), limit).await?
            )),
            Operation::Typing { target } => {
                adapter.typing(&target).await?;
                Ok(Value::Null)
            }
            Operation::Template {
                target,
                name,
                language,
                components,
            } => match self {
                Self::Whatsapp(adapter) => Ok(json!(
                    adapter
                        .send_template(&target, &name, &language, components)
                        .await?
                )),
                Self::Slack(_) => Err(Error::Unsupported("WhatsApp template")),
            },
        }
    }
}

pub fn utility(name: &str, input: &str) -> Result<Value> {
    match name {
        "conversation" => {
            let key: ConversationKey = parse(input)?;
            key.validate()?;
            Ok(json!(key))
        }
        "ui" => Ok(json!(Content::Ui(UiDocument::parse(input)?.render()?))),
        "ui_schema" => Ok(match parse::<Option<Provider>>(input)? {
            Some(provider) => UiDocument::schema_for(provider),
            None => UiDocument::schema(),
        }),
        "patch_ui" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Patch {
                document: UiDocument,
                expected: u32,
                changes: Vec<UiPatch>,
            }
            let mut patch: Patch = parse(input)?;
            patch.document.patch(patch.expected, patch.changes)?;
            Ok(json!(patch.document))
        }
        "content" => {
            let content: Content = parse(input)?;
            content.validate()?;
            Ok(json!(content))
        }
        "split_text" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Split {
                text: String,
                max_chars: usize,
            }
            let args: Split = parse(input)?;
            Ok(json!(split_text(&args.text, args.max_chars)?))
        }
        _ => Err(Error::Unsupported("binding utility")),
    }
}

/// THREAT[TM-SEND-001]: preserve unknown/partial acceptance and confirmed receipts.
/// THREAT[TM-SECRET-001]: errors contain classifications, never raw JSON/credentials.
pub fn error_value(error: &Error) -> Value {
    let (code, message) = match error {
        Error::InvalidInput(_) => ("InvalidInput", error.to_string()),
        Error::Authentication => ("Authentication", error.to_string()),
        Error::Scope => ("Scope", error.to_string()),
        Error::Unsupported(_) => ("Unsupported", error.to_string()),
        Error::Capacity(_) => ("Capacity", error.to_string()),
        Error::Rejected { .. } => ("Rejected", "provider rejected operation".into()),
        Error::RateLimited { .. } => ("RateLimited", "provider rate limited operation".into()),
        Error::Transport => ("Transport", error.to_string()),
        Error::DeliveryUnknown => ("DeliveryUnknown", error.to_string()),
        Error::PartialDelivery { .. } => (
            "PartialDelivery",
            "partial delivery; inspect confirmed receipts before recovery".into(),
        ),
        Error::Observed(source) => return error_value(source),
        Error::Cancelled => ("Cancelled", error.to_string()),
        Error::DeadlineExceeded => ("DeadlineExceeded", error.to_string()),
        Error::ReplyWindowClosed => ("ReplyWindowClosed", error.to_string()),
        Error::InvalidResponse => ("InvalidResponse", error.to_string()),
        Error::Handler(_) => ("Handler", "handler failed".into()),
    };
    let mut value = json!({"code":code,"message":message});
    if let Error::RateLimited { retry_after } = error {
        value["retry_after_ms"] = json!(retry_after.as_millis().min(u64::MAX as u128) as u64);
    }
    if let Error::PartialDelivery { confirmed, source } = error {
        value["confirmed"] = json!(confirmed);
        value["source"] = error_value(source);
    }
    value
}
pub fn envelope(result: Result<Value>) -> String {
    match result {
        Ok(value) => json!({"ok":true,"value":value}).to_string(),
        Err(error) => json!({"ok":false,"error":error_value(&error)}).to_string(),
    }
}

#[cfg(test)]
mod tests;
