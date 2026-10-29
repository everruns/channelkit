//! Synthetic signed HTTP plus a separate loopback provider; never live account proof.
use crate::{Binding, Error, Result, store::Run};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    routing::post,
};
use channelkit::{
    Adapter, Capabilities, Content, Ingress, Message, MessageRef, Provider, Receipt, WebhookRequest,
};
use channelkit_hitl::{Snapshot, fixtures};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
    process::{Child, Command},
    task::JoinHandle,
};

pub const ADMIN_TOKEN: &str = "synthetic-offline-operator-token-00000001";
#[derive(Clone)]
struct Capture {
    sends: Arc<Mutex<Vec<Value>>>,
    status: Arc<AtomicU16>,
}
pub struct MockProvider {
    pub origin: String,
    pub sends: Arc<Mutex<Vec<Value>>>,
    pub status: Arc<AtomicU16>,
    task: JoinHandle<()>,
}
impl Drop for MockProvider {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl MockProvider {
    pub async fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let capture = Capture {
            sends: Arc::new(Mutex::new(vec![])),
            status: Arc::new(AtomicU16::new(200)),
        };
        let sends = capture.sends.clone();
        let status = capture.status.clone();
        let router = Router::new()
            .route("/slack/{method}", post(slack))
            .route("/whatsapp/{*path}", post(whatsapp))
            .layer(DefaultBodyLimit::max(channelkit::MAX_WEBHOOK_BYTES))
            .with_state(capture);
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self {
            origin,
            sends,
            status,
            task,
        })
    }
}
fn capture(state: Capture, body: Value) -> usize {
    let mut sends = state.sends.lock().expect("synthetic capture lock");
    sends.push(body);
    sends.len()
}
async fn slack(
    State(state): State<Capture>,
    Json(body): Json<Value>,
) -> (axum::http::StatusCode, Json<Value>) {
    let status = axum::http::StatusCode::from_u16(state.status.load(Ordering::Relaxed))
        .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    let index = capture(state, body);
    (
        status,
        Json(json!({"ok":true,"ts":format!("200.{index:06}")})),
    )
}
async fn whatsapp(
    State(state): State<Capture>,
    Json(body): Json<Value>,
) -> (axum::http::StatusCode, Json<Value>) {
    let status = axum::http::StatusCode::from_u16(state.status.load(Ordering::Relaxed))
        .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    let index = capture(state, body);
    (
        status,
        Json(json!({"messages":[{"id":format!("wamid.{index}")}]})),
    )
}

struct CrashAfterAcceptance(Arc<dyn Adapter>);
#[channelkit::async_trait]
impl Adapter for CrashAfterAcceptance {
    fn provider(&self) -> Provider {
        self.0.provider()
    }
    fn installation(&self) -> &str {
        self.0.installation()
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities()
    }
    fn receive(&self, input: &WebhookRequest) -> channelkit::Result<Ingress> {
        self.0.receive(input)
    }
    async fn post(
        &self,
        key: &channelkit::ConversationKey,
        content: Content,
    ) -> channelkit::Result<Receipt> {
        self.0.post(key, content).await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> channelkit::Result<()> {
        self.0.react(target, emoji).await
    }
    async fn reply(&self, source: &Message, content: Content) -> channelkit::Result<Receipt> {
        let _receipt = self.0.reply(source, content).await?;
        std::process::exit(86)
    }
}
pub fn bindings(origin: &str, crash: bool) -> Result<Vec<Binding>> {
    validate_origin(origin)?;
    let slack =
        channelkit_slack::Slack::new("hitl-demo", "T-demo", "synthetic", fixtures::SIGNING_SECRET)?
            .api_origin(&format!("{origin}/slack"))?;
    let whatsapp = channelkit_whatsapp::WhatsApp::new(
        "hitl-demo",
        "P-demo",
        "synthetic",
        fixtures::SIGNING_SECRET,
        "synthetic-get-token",
    )?
    .api_origin(&format!("{origin}/whatsapp"))?;
    let adapters: Vec<Arc<dyn Adapter>> = vec![Arc::new(slack), Arc::new(whatsapp)];
    adapters
        .into_iter()
        .map(|adapter| {
            let approver = fixtures::allowed_actor(adapter.provider())
                .map_err(Error::Actor)?
                .into();
            Ok(Binding {
                adapter: if crash {
                    Arc::new(CrashAfterAcceptance(adapter))
                } else {
                    adapter
                },
                approver,
            })
        })
        .collect()
}
pub fn message(provider: Provider, nonce: u64) -> Result<WebhookRequest> {
    let request = fixtures::message(provider).map_err(Error::Actor)?;
    let mut body: Value = serde_json::from_slice(&request.body)?;
    match provider {
        Provider::Slack => {
            body["event_id"] = json!(format!("service-message-{nonce}"));
            body["event"]["ts"] = json!(format!("{}.{nonce:06}", fixtures::now()));
        }
        Provider::Whatsapp => {
            body["entry"][0]["changes"][0]["value"]["messages"][0]["id"] =
                json!(format!("wamid.input.{nonce}"))
        }
        _ => return Err(Error::Invalid),
    }
    sign(provider, body, false)
}
pub fn decision(
    snapshot: &Snapshot,
    approve: bool,
    actor: &str,
    nonce: u64,
) -> Result<WebhookRequest> {
    let provider = snapshot.source.reference.conversation.provider;
    let request = fixtures::decision(snapshot, approve, actor).map_err(Error::Actor)?;
    let mut body: Value = if provider == Provider::Slack {
        let fields = url::form_urlencoded::parse(&request.body)
            .collect::<std::collections::BTreeMap<_, _>>();
        serde_json::from_str(fields.get("payload").ok_or(Error::Invalid)?)?
    } else {
        serde_json::from_slice(&request.body)?
    };
    match provider {
        Provider::Slack => {
            body["actions"][0]["action_ts"] = json!(format!("{}.{nonce:06}", fixtures::now()))
        }
        Provider::Whatsapp => {
            body["entry"][0]["changes"][0]["value"]["messages"][0]["id"] =
                json!(format!("wamid.decision.{nonce}"))
        }
        _ => return Err(Error::Invalid),
    }
    sign(provider, body, provider == Provider::Slack)
}
fn sign(provider: Provider, value: Value, form: bool) -> Result<WebhookRequest> {
    let body = if form {
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &value.to_string())
            .finish()
            .into_bytes()
    } else {
        value.to_string().into_bytes()
    };
    let timestamp = fixtures::now().to_string();
    let mut mac = Hmac::<Sha256>::new_from_slice(fixtures::SIGNING_SECRET.as_bytes())
        .map_err(|_| Error::Invalid)?;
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
    Ok(if provider == Provider::Slack {
        request
            .header("x-slack-request-timestamp", timestamp)
            .header("x-slack-signature", format!("v0={digest}"))
    } else {
        request.header("x-hub-signature-256", format!("sha256={digest}"))
    })
}
pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}
pub async fn deliver(
    client: &reqwest::Client,
    origin: &str,
    provider: Provider,
    request: WebhookRequest,
) -> Result<reqwest::Response> {
    let mut url = url::Url::parse(&format!(
        "{origin}/webhooks/{}/hitl-demo",
        provider.as_str()
    ))
    .map_err(|_| Error::Invalid)?;
    url.query_pairs_mut().extend_pairs(&request.query);
    let mut send = client
        .request(
            reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|_| Error::Invalid)?,
            url,
        )
        .body(request.body);
    for (name, value) in request.headers {
        send = send.header(name, value);
    }
    Ok(send.send().await?)
}
pub async fn runs(client: &reqwest::Client, origin: &str) -> Result<Vec<Run>> {
    let rows: Vec<Value> = client
        .get(format!("{origin}/runs"))
        .bearer_auth(ADMIN_TOKEN)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut output = vec![];
    for row in rows {
        let id = row["id"].as_str().ok_or(Error::Invalid)?;
        let run = client
            .get(format!("{origin}/runs/{id}"))
            .bearer_auth(ADMIN_TOKEN)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        output.push(run);
    }
    Ok(output)
}
pub async fn wait_phase(client: &reqwest::Client, origin: &str, phase: &str) -> Result<Run> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(run) = runs(client, origin)
            .await?
            .into_iter()
            .find(|run| run.phase == phase)
        {
            return Ok(run);
        }
        if tokio::time::Instant::now() > deadline {
            return Err(Error::Demo("phase deadline exceeded"));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
pub struct ServiceProcess {
    pub origin: String,
    pub child: Child,
}
impl ServiceProcess {
    pub async fn start(
        binary: &Path,
        directory: &Path,
        provider_origin: &str,
        paused: bool,
        crash: bool,
    ) -> Result<Self> {
        let mut command = Command::new(binary);
        command
            .args(["serve"])
            .arg(directory)
            .arg("--offline")
            .env("SERVICE_LISTEN", "127.0.0.1:0")
            .env("SERVICE_TEST_API_ORIGIN", provider_origin)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true);
        if paused {
            command.arg("--paused");
        }
        if crash {
            command.arg("--crash-after-send");
        }
        let mut child = command.spawn()?;
        let stdout = child.stdout.take().ok_or(Error::Invalid)?;
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        tokio::time::timeout(Duration::from_secs(10), reader.read_line(&mut line))
            .await
            .map_err(|_| Error::Demo("server startup deadline"))??;
        let origin = line
            .trim()
            .strip_prefix("Listening ")
            .ok_or(Error::Demo("server did not start"))?
            .to_owned();
        Ok(Self { origin, child })
    }
    pub async fn stop(mut self) -> Result<()> {
        self.child.kill().await?;
        self.child.wait().await?;
        Ok(())
    }
}
pub fn directory(label: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "channelkit-service-{label}-{}-{stamp}-{serial}",
        std::process::id()
    ))
}
pub async fn run(binary: &Path) -> Result<()> {
    let mock = MockProvider::start().await?;
    let client = client()?;
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let directory = directory(provider.as_str());
        let before = mock.sends.lock().map_err(|_| Error::StorageLock)?.len();
        let service = ServiceProcess::start(binary, &directory, &mock.origin, true, false).await?;
        if deliver(&client, &service.origin, provider, message(provider, 1)?)
            .await?
            .status()
            != 200
        {
            return Err(Error::Demo("message acceptance failed"));
        }
        if !runs(&client, &service.origin).await?.is_empty() {
            return Err(Error::Demo("paused host executed work"));
        }
        service.stop().await?;
        let service = ServiceProcess::start(binary, &directory, &mock.origin, false, false).await?;
        let waiting = wait_phase(&client, &service.origin, "Waiting").await?;
        service.stop().await?;
        let service = ServiceProcess::start(binary, &directory, &mock.origin, false, false).await?;
        let request = decision(&waiting.snapshot, true, &waiting.snapshot.allowed_actor, 2)?;
        if deliver(&client, &service.origin, provider, request.clone())
            .await?
            .status()
            != 200
        {
            return Err(Error::Demo("decision acceptance failed"));
        }
        wait_phase(&client, &service.origin, "Complete").await?;
        if deliver(&client, &service.origin, provider, request)
            .await?
            .status()
            != 200
        {
            return Err(Error::Demo("duplicate acknowledgement failed"));
        }
        service.stop().await?;
        if mock.sends.lock().map_err(|_| Error::StorageLock)?.len() != before + 2 {
            return Err(Error::Demo("unexpected duplicate output"));
        }
        println!(
            "{}: signed HTTP -> SQLite commit -> process restart -> approval -> process restart -> decision -> reply; exactly two simulated provider sends",
            provider.as_str()
        );
        println!(
            "SQLite checkpoint: {}",
            directory.join("host.sqlite").display()
        );
    }
    println!(
        "Service/SQLite demo PASS; loopback traffic and synthetic signatures only, no live-provider proof."
    );
    Ok(())
}

pub fn validate_origin(origin: &str) -> Result<()> {
    let parsed = url::Url::parse(origin).map_err(|_| Error::Invalid)?;
    if parsed.scheme() != "http"
        || !parsed
            .host_str()
            .and_then(|host| host.parse::<std::net::IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback())
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

/// Local-only controls mint synthetic fixture signatures, never production credentials.
pub async fn control(args: &[String]) -> Result<()> {
    let origin = args.get(1).ok_or(Error::Invalid)?;
    validate_origin(origin)?;
    let client = client()?;
    let nonce = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Invalid)?
            .as_micros(),
    )
    .map_err(|_| Error::Invalid)?;
    let (provider, request) = match args[0].as_str() {
        "send-demo" if args.len() == 3 => {
            let provider = args[2].parse()?;
            (provider, message(provider, nonce)?)
        }
        "decide-demo" if args.len() == 4 && matches!(args[3].as_str(), "approve" | "deny") => {
            let run = runs(&client, origin)
                .await?
                .into_iter()
                .find(|run| run.id == args[2])
                .ok_or(Error::Invalid)?;
            (
                run.snapshot.source.reference.conversation.provider,
                decision(
                    &run.snapshot,
                    args[3] == "approve",
                    &run.snapshot.allowed_actor,
                    nonce,
                )?,
            )
        }
        _ => return Err(Error::Invalid),
    };
    let response = deliver(&client, origin, provider, request).await?;
    if response.status() != 200 {
        return Err(Error::Demo("synthetic webhook was not accepted"));
    }
    println!(
        "Synthetic {} webhook accepted into SQLite; inspect /runs for execution state.",
        provider.as_str()
    );
    Ok(())
}
