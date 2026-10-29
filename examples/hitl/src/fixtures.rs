//! Synthetic signed provider input and simulated output. Never real credentials/traffic.
use crate::{Result, Snapshot};
use channelkit::{
    Adapter, Provider, WebhookRequest, async_trait,
    http::{Request, Response, Transport},
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    fs::OpenOptions,
    io::Write,
    path::Path,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub const SIGNING_SECRET: &str = "synthetic-hitl-signing-secret";
const INSTALLATION: &str = "hitl-demo";

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn allowed_actor(provider: Provider) -> Result<&'static str> {
    Ok(match provider {
        Provider::Slack => "U-approver",
        Provider::Whatsapp => "15550000001",
        _ => return Err("HITL fixtures support Slack and WhatsApp".into()),
    })
}

pub fn adapter(
    provider: Provider,
    directory: &Path,
    crash_after_send: bool,
) -> Result<Arc<dyn Adapter>> {
    let transport = Arc::new(SimulatedProvider {
        provider,
        ledger: directory.join("provider.jsonl"),
        crash_after_send,
    });
    Ok(match provider {
        Provider::Slack => Arc::new(
            channelkit_slack::Slack::new(
                INSTALLATION,
                "T-demo",
                "synthetic-token",
                SIGNING_SECRET,
            )?
            .transport(transport),
        ),
        Provider::Whatsapp => Arc::new(
            channelkit_whatsapp::WhatsApp::new(
                INSTALLATION,
                "P-demo",
                "synthetic-token",
                SIGNING_SECRET,
                "synthetic-get-token",
            )?
            .transport(transport),
        ),
        _ => return Err(channelkit::Error::Unsupported("HITL fixture provider").into()),
    })
}

struct SimulatedProvider {
    provider: Provider,
    ledger: std::path::PathBuf,
    crash_after_send: bool,
}
#[async_trait]
impl Transport for SimulatedProvider {
    async fn execute(&self, request: Request) -> channelkit::Result<Response> {
        let payload: Value = serde_json::from_slice(&request.body)
            .map_err(|_| channelkit::Error::InvalidResponse)?;
        let card = match self.provider {
            Provider::Slack => payload["blocks"].is_array(),
            Provider::Whatsapp => payload["type"] == "interactive",
            _ => return Err(channelkit::Error::Unsupported("HITL fixture provider")),
        };
        let id = match (self.provider, card) {
            (Provider::Slack, true) => "200.001",
            (Provider::Slack, false) => "200.002",
            (Provider::Whatsapp, true) => "wamid.card",
            (Provider::Whatsapp, false) => "wamid.reply",
            _ => return Err(channelkit::Error::Unsupported("HITL fixture provider")),
        };
        // The simulated provider ledger persists independently from actor checkpoints.
        // Headers are deliberately never recorded.
        let append = || -> std::io::Result<()> {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.ledger)?;
            writeln!(file, "{}", json!({"id":id,"payload":payload}))?;
            file.sync_all()
        };
        append().map_err(|_| channelkit::Error::Transport)?;
        if self.crash_after_send {
            // Exercise acceptance-before-receipt/checkpoint recovery in a child process.
            std::process::exit(86);
        }
        let body = match self.provider {
            Provider::Slack => json!({"ok":true,"ts":id}),
            Provider::Whatsapp => json!({"messages":[{"id":id}]}),
            _ => return Err(channelkit::Error::Unsupported("HITL fixture provider")),
        };
        Ok(Response {
            status: 200,
            headers: Default::default(),
            body: body.to_string().into_bytes(),
        })
    }
}

pub fn message(provider: Provider) -> Result<WebhookRequest> {
    let timestamp = now();
    let body = match provider {
        Provider::Slack => json!({
            "type":"event_callback","team_id":"T-demo","event_id":"demo-request",
            "event":{"type":"app_mention","channel":"C-demo","user":"U-requester",
                "ts":format!("{timestamp}.001"),"text":"Prepare a short project update."}
        }),
        Provider::Whatsapp => whatsapp(json!({
            "id":"wamid.request","from":"15550000001","timestamp":timestamp.to_string(),
            "type":"text","text":{"body":"Prepare a short project update."}
        })),
        _ => return Err(channelkit::Error::Unsupported("HITL fixture provider").into()),
    };
    sign(provider, body.to_string().into_bytes(), false)
}

pub fn decision(snapshot: &Snapshot, approve: bool, actor: &str) -> Result<WebhookRequest> {
    let card = &snapshot
        .approval
        .as_ref()
        .expect("waiting actor has a card")
        .messages[0];
    let body = match card.conversation.provider {
        Provider::Slack => json!({
            "type":"block_actions","team":{"id":"T-demo"},"channel":{"id":"C-demo"},
            "user":{"id":actor},
            "message":{"ts":card.id,"thread_ts":card.conversation.thread},
            "actions":[{"action_id":snapshot.action_id(approve),"value":"decision","action_ts":format!("{}.002",now())}]
        }),
        Provider::Whatsapp => whatsapp(json!({
            "id":format!("wamid.decision.{}",now()),"from":actor,"timestamp":now().to_string(),
            "context":{"id":card.id},"type":"interactive",
            "interactive":{"type":"button_reply","button_reply":{"id":snapshot.action_id(approve),"title":"Decision"}}
        })),
        _ => return Err(channelkit::Error::Unsupported("HITL fixture provider").into()),
    };
    if card.conversation.provider == Provider::Slack {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &body.to_string())
            .finish();
        sign(Provider::Slack, body.into_bytes(), true)
    } else {
        sign(Provider::Whatsapp, body.to_string().into_bytes(), false)
    }
}

fn whatsapp(message: Value) -> Value {
    json!({"object":"whatsapp_business_account","entry":[{"changes":[{"value":{
        "metadata":{"phone_number_id":"P-demo"},"messages":[message]
    }}]}]})
}

fn sign(provider: Provider, body: Vec<u8>, form: bool) -> Result<WebhookRequest> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(SIGNING_SECRET.as_bytes()).expect("synthetic HMAC key");
    let timestamp = now().to_string();
    if provider == Provider::Slack {
        mac.update(format!("v0:{timestamp}:").as_bytes());
    }
    mac.update(&body);
    let digest = hex::encode(mac.finalize().into_bytes());
    let request = WebhookRequest::post(body).header(
        "content-type",
        if form {
            "application/x-www-form-urlencoded"
        } else {
            "application/json"
        },
    );
    Ok(match provider {
        Provider::Slack => request
            .header("x-slack-request-timestamp", timestamp)
            .header("x-slack-signature", format!("v0={digest}")),
        Provider::Whatsapp => request.header("x-hub-signature-256", format!("sha256={digest}")),
        _ => return Err(channelkit::Error::Unsupported("HITL fixture provider").into()),
    })
}
