//! An unpublished application embedding Channelkit: HTTP, SQLite and execution stay here.
pub mod demo;
pub mod store;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use channelkit::{Adapter, EventKind, MAX_WEBHOOK_BYTES, Provider, WebhookRequest};
use channelkit_hitl::{Checkpoint, Phase};
use hmac::{Hmac, Mac};
use serde_json::json;
use sha2::Sha256;
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use store::{Database, Run};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid configuration or request")]
    Invalid,
    #[error("missing environment variable: {0}")]
    Missing(&'static str),
    #[error("HTTP client failed")]
    Http(#[from] reqwest::Error),
    #[error("demo expectation failed: {0}")]
    Demo(&'static str),
    #[error("example capacity reached")]
    Capacity,
    #[error("event identity conflicts with stored input")]
    Conflict,
    #[error("another process owns the example database")]
    Owned,
    #[error("unsupported database schema")]
    Schema,
    #[error("database synchronization unavailable")]
    StorageLock,
    #[error("database operation failed")]
    Sql(#[from] rusqlite::Error),
    #[error("filesystem operation failed")]
    Io(#[from] std::io::Error),
    #[error("invalid stored record")]
    Json(#[from] serde_json::Error),
    #[error("actor transition failed")]
    Actor(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("provider operation failed")]
    Provider(#[from] channelkit::Error),
    #[error("blocking task failed")]
    Join(#[from] tokio::task::JoinError),
}
pub type Result<T> = std::result::Result<T, Error>;
pub struct Binding {
    pub adapter: Arc<dyn Adapter>,
    pub approver: String,
}
#[derive(Clone)]
pub struct Host {
    pub database: Database,
    bindings: Arc<BTreeMap<(Provider, String), Binding>>,
    admin_tag: [u8; 32],
    stepping: Arc<tokio::sync::Mutex<()>>,
    clock: channelkit::http::provider::Clock,
}
impl Host {
    pub fn new(database: Database, bindings: Vec<Binding>, admin_token: &str) -> Result<Self> {
        channelkit::http::provider::validate_secret(admin_token)?;
        if admin_token.len() < 32 || bindings.is_empty() || bindings.len() > 16 {
            return Err(Error::Invalid);
        }
        let mut registry = BTreeMap::new();
        for binding in bindings {
            if binding.approver.is_empty()
                || binding.approver.len() > 256
                || !matches!(
                    binding.adapter.provider(),
                    Provider::Slack | Provider::Whatsapp
                )
            {
                return Err(Error::Invalid);
            }
            let key = (
                binding.adapter.provider(),
                binding.adapter.installation().into(),
            );
            if registry.insert(key, binding).is_some() {
                return Err(Error::Invalid);
            }
        }
        let mut mac =
            Hmac::<Sha256>::new_from_slice(admin_token.as_bytes()).map_err(|_| Error::Invalid)?;
        mac.update(b"channelkit example operator");
        Ok(Self {
            database,
            bindings: Arc::new(registry),
            admin_tag: mac.finalize().into_bytes().into(),
            stepping: Arc::new(tokio::sync::Mutex::new(())),
            clock: Arc::new(channelkit::http::provider::unix_now),
        })
    }
    pub fn clock(mut self, clock: channelkit::http::provider::Clock) -> Self {
        self.clock = clock;
        self
    }
    pub fn router(&self) -> Router {
        Router::new()
            .route("/healthz", get(|| async { Json(json!({"status":"ok"})) }))
            .route(
                "/webhooks/{provider}/{installation}",
                get(webhook).post(webhook),
            )
            .route("/status", get(status))
            .route("/runs", get(list_runs))
            .route("/runs/{id}", get(get_run))
            .layer(DefaultBodyLimit::max(MAX_WEBHOOK_BYTES))
            .with_state(self.clone())
    }
    fn authorized(&self, headers: &HeaderMap) -> bool {
        let Some(token) = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|v| v.len() <= 16384)
        else {
            return false;
        };
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(token.as_bytes()) else {
            return false;
        };
        mac.update(b"channelkit example operator");
        mac.verify_slice(&self.admin_tag).is_ok()
    }
    /// One host-owned worker. Blocking SQLite work never runs on the HTTP executor.
    pub async fn tick(&self) -> Result<()> {
        let _exclusive = self.stepping.lock().await;
        let host = self.clone();
        tokio::task::spawn_blocking(move || host.step(tokio::runtime::Handle::current())).await?
    }
    fn step(&self, runtime: tokio::runtime::Handle) -> Result<()> {
        let now = (self.clock)();
        for pending in self.database.pending()? {
            let Some(binding) = self
                .bindings
                .get(&(pending.provider, pending.installation.clone()))
            else {
                self.database.finish_event(pending.id, "failed")?;
                continue;
            };
            let status = match &pending.event.kind {
                EventKind::Message(message) => {
                    let id = Database::workflow_id(&message.reference)?;
                    let checkpoint = self.database.checkpoint(id);
                    if channelkit_hitl::accept_message(
                        &checkpoint,
                        pending.event,
                        &binding.approver,
                        pending.accepted_at.saturating_add(86400),
                    )
                    .is_ok()
                    {
                        "processed"
                    } else {
                        "failed"
                    }
                }
                EventKind::Action(action) => {
                    if action.actor.id != binding.approver || action.actor.is_bot {
                        self.database.finish_event(pending.id, "ignored")?;
                        continue;
                    }
                    let approval = action
                        .id
                        .split_once(':')
                        .filter(|(kind, id)| matches!(*kind, "approve" | "deny") && id.len() == 64)
                        .map(|(_, id)| id);
                    if let Some(approval) = approval
                        && let Some(id) = self.database.approval_run(
                            pending.provider,
                            &pending.installation,
                            approval,
                        )?
                    {
                        let checkpoint = self.database.checkpoint(id);
                        let snapshot = checkpoint
                            .load()
                            .map_err(Error::Actor)?
                            .ok_or(Error::Invalid)?;
                        if matches!(snapshot.phase, Phase::SendingApproval | Phase::SendingReply) {
                            "blocked"
                        } else {
                            match channelkit_hitl::accept_decision(&checkpoint, pending.event, now)
                                .map_err(Error::Actor)?
                            {
                                channelkit_hitl::DecisionOutcome::Accepted => "processed",
                                _ => "ignored",
                            }
                        }
                    } else {
                        "ignored"
                    }
                }
                _ => "ignored",
            };
            // A crash between snapshot commit and this marker safely replays the idempotent
            // acceptance/decision transition. No provider operation occurs in this phase.
            self.database.finish_event(pending.id, status)?;
        }
        for id in self.database.ready(now)? {
            let checkpoint = self.database.checkpoint(&id);
            let snapshot = checkpoint
                .load()
                .map_err(Error::Actor)?
                .ok_or(Error::Invalid)?;
            let key = &snapshot.source.reference.conversation;
            let Some(binding) = self.bindings.get(&(key.provider, key.installation.clone())) else {
                self.database.block(&id)?;
                continue;
            };
            if runtime
                .block_on(channelkit_hitl::advance(
                    &checkpoint,
                    binding.adapter.as_ref(),
                    (self.clock)(),
                ))
                .is_err()
            {
                self.database.block(&id)?;
            }
        }
        Ok(())
    }
    pub async fn worker(&self, cancel: channelkit::CancellationToken) {
        while !cancel.is_cancelled() {
            if self.tick().await.is_err() {
                eprintln!("Worker step failed; durable input retained for inspection.");
            }
            tokio::select! {_ = cancel.cancelled()=>break,_=tokio::time::sleep(Duration::from_millis(100))=>{}}
        }
    }
}
async fn webhook(
    State(host): State<Host>,
    Path((name, installation)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    Query(query): Query<BTreeMap<String, String>>,
    bytes: Bytes,
) -> Response {
    let Ok(provider) = name.parse::<Provider>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(binding) = host.bindings.get(&(provider, installation.clone())) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if headers
        .keys()
        .any(|key| headers.get_all(key).iter().count() > 1)
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let request = WebhookRequest {
        method: method.to_string(),
        headers: headers
            .iter()
            .filter_map(|(key, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|value| (key.to_string(), value.into()))
            })
            .collect(),
        query,
        body: bytes.to_vec(),
    };
    let ingress = match binding.adapter.receive(&request) {
        Ok(ingress) => ingress,
        Err(channelkit::Error::Authentication) => return StatusCode::UNAUTHORIZED.into_response(),
        Err(channelkit::Error::Scope) => return StatusCode::FORBIDDEN.into_response(),
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    if !ingress.events.is_empty() {
        let db = host.database.clone();
        match tokio::task::spawn_blocking(move || {
            db.enqueue(provider, &installation, &ingress.events, (host.clock)())
        })
        .await
        {
            Ok(Ok(_)) => {}
            Ok(Err(Error::Conflict)) => return StatusCode::CONFLICT.into_response(),
            _ => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }
    (
        StatusCode::from_u16(ingress.response.status).unwrap_or(StatusCode::OK),
        [("content-type", ingress.response.content_type)],
        ingress.response.body,
    )
        .into_response()
}
async fn load_runs(host: &Host) -> Result<Vec<Run>> {
    let db = host.database.clone();
    tokio::task::spawn_blocking(move || db.runs()).await?
}
async fn list_runs(State(host): State<Host>, headers: HeaderMap) -> Response {
    if !host.authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match load_runs(&host).await {
        Ok(runs) => {
            let summaries = runs.iter().map(|run| {
                json!({"id":run.id,"phase":run.phase,"blocked":run.blocked,"error":run.error})
            }).collect::<Vec<_>>();
            Json(summaries).into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn get_run(State(host): State<Host>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    if !host.authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match load_runs(&host).await {
        Ok(runs) => match runs.into_iter().find(|run| run.id == id) {
            Some(run) => Json(run).into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        },
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn status(State(host): State<Host>, headers: HeaderMap) -> Response {
    if !host.authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let db = host.database.clone();
    match tokio::task::spawn_blocking(move || db.counts()).await {
        Ok(Ok(counts)) => Json(counts).into_response(),
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
