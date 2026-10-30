use channelkit::{Event, EventKind, Provider, WebhookRequest};
use channelkit_hitl::{Checkpoint, fixtures};
use channelkit_webhook_service::{
    Error, Host, demo,
    store::{Database, Limits},
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use tokio::task::JoinHandle;
struct Server {
    origin: String,
    task: JoinHandle<()>,
    stop: channelkit::CancellationToken,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.cancel();
        self.task.abort();
    }
}
impl Server {
    async fn start(host: &Host) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let router = host.router();
        let stop = channelkit::CancellationToken::new();
        let token = stop.clone();
        let task = tokio::spawn(async move {
            axum::serve(listener, router)
                .with_graceful_shutdown(token.cancelled_owned())
                .await
                .unwrap();
        });
        Self { origin, task, stop }
    }
}
fn event(provider: Provider, nonce: u64) -> Event {
    let adapter = demo::bindings("http://127.0.0.1:1", false)
        .unwrap()
        .into_iter()
        .find(|b| b.adapter.provider() == provider)
        .unwrap()
        .adapter;
    adapter
        .receive(&demo::message(provider, nonce).unwrap())
        .unwrap()
        .events
        .remove(0)
}
async fn setup(
    limits: Limits,
) -> (
    demo::MockProvider,
    std::path::PathBuf,
    Host,
    Server,
    reqwest::Client,
) {
    let mock = demo::MockProvider::start().await.unwrap();
    let directory = demo::directory("test");
    let db = Database::open(&directory, limits).unwrap();
    let host = Host::new(
        db,
        demo::bindings(&mock.origin, false).unwrap(),
        demo::ADMIN_TOKEN,
    )
    .unwrap();
    let server = Server::start(&host).await;
    let client = demo::client().unwrap();
    (mock, directory, host, server, client)
}
async fn post(
    client: &reqwest::Client,
    server: &Server,
    provider: Provider,
    request: WebhookRequest,
) -> u16 {
    demo::deliver(client, &server.origin, provider, request)
        .await
        .unwrap()
        .status()
        .as_u16()
}
fn resign_slack(mut request: WebhookRequest, body: Vec<u8>) -> WebhookRequest {
    let timestamp = &request.headers["x-slack-request-timestamp"];
    let mut mac = Hmac::<Sha256>::new_from_slice(fixtures::SIGNING_SECRET.as_bytes()).unwrap();
    mac.update(format!("v0:{timestamp}:").as_bytes());
    mac.update(&body);
    request.body = body;
    request.headers.insert(
        "x-slack-signature".into(),
        format!("v0={}", hex::encode(mac.finalize().into_bytes())),
    );
    request
}
#[tokio::test]
async fn real_http_commits_before_ack_and_explicit_worker_finishes_authorized_work() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let (mock, directory, host, server, client) = setup(Limits::default()).await;
        let request = demo::message(provider, 1).unwrap();
        assert_eq!(post(&client, &server, provider, request.clone()).await, 200);
        assert_eq!(host.database.counts().unwrap()["pending"], 1);
        assert!(host.database.runs().unwrap().is_empty());
        assert!(mock.sends.lock().unwrap().is_empty());
        assert_eq!(post(&client, &server, provider, request).await, 200);
        assert_eq!(host.database.counts().unwrap()["pending"], 1);
        host.tick().await.unwrap();
        let waiting = host.database.runs().unwrap().remove(0);
        assert_eq!(waiting.phase, "Waiting");
        assert_eq!(mock.sends.lock().unwrap().len(), 1);
        let wrong = demo::decision(&waiting.snapshot, true, "unapproved", 2).unwrap();
        assert_eq!(post(&client, &server, provider, wrong).await, 200);
        host.tick().await.unwrap();
        assert_eq!(host.database.counts().unwrap()["ignored"], 1);
        assert_eq!(mock.sends.lock().unwrap().len(), 1);
        let approved =
            demo::decision(&waiting.snapshot, true, &waiting.snapshot.allowed_actor, 3).unwrap();
        assert_eq!(
            post(&client, &server, provider, approved.clone()).await,
            200
        );
        host.tick().await.unwrap();
        let complete = host.database.runs().unwrap().remove(0);
        assert_eq!(complete.phase, "Complete");
        assert!(complete.snapshot.decision.is_some());
        assert!(complete.snapshot.reply.is_some());
        assert_eq!(post(&client, &server, provider, approved).await, 200);
        let deny =
            demo::decision(&waiting.snapshot, false, &waiting.snapshot.allowed_actor, 4).unwrap();
        assert_eq!(post(&client, &server, provider, deny).await, 200);
        host.tick().await.unwrap();
        assert_eq!(mock.sends.lock().unwrap().len(), 2);
        let bytes = std::fs::read(directory.join("host.sqlite")).unwrap();
        for secret in [
            demo::ADMIN_TOKEN,
            fixtures::SIGNING_SECRET,
            "x-slack-signature",
            "authorization",
        ] {
            assert!(!bytes.windows(secret.len()).any(|v| v == secret.as_bytes()));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(directory.join("host.sqlite"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }
}
#[tokio::test]
async fn operator_endpoints_and_provider_scope_are_authenticated() {
    let (mock, _directory, host, server, client) = setup(Limits::default()).await;
    for path in ["/runs", "/runs/missing", "/status"] {
        for token in [None, Some("wrong")] {
            let mut request = client.get(format!("{}{path}", server.origin));
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            assert_eq!(request.send().await.unwrap().status(), 401);
        }
    }
    assert_eq!(
        client
            .get(format!("{}/healthz", server.origin))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        client
            .get(format!("{}/runs/missing", server.origin))
            .bearer_auth(demo::ADMIN_TOKEN)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let status: Value = client
        .get(format!("{}/status", server.origin))
        .bearer_auth(demo::ADMIN_TOKEN)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status, json!({}));
    for path in ["/webhooks/unknown/hitl-demo", "/webhooks/slack/wrong"] {
        assert_eq!(
            client
                .post(format!("{}{path}", server.origin))
                .body("{}")
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
    }
    let mut request = demo::message(Provider::Slack, 1).unwrap();
    request.body.push(b' ');
    assert_eq!(post(&client, &server, Provider::Slack, request).await, 401);
    let request = demo::message(Provider::Slack, 1).unwrap();
    let mut foreign: Value = serde_json::from_slice(&request.body).unwrap();
    foreign["team_id"] = json!("another-team");
    assert_eq!(
        post(
            &client,
            &server,
            Provider::Slack,
            resign_slack(request.clone(), foreign.to_string().into_bytes())
        )
        .await,
        403
    );
    assert_eq!(
        post(
            &client,
            &server,
            Provider::Slack,
            resign_slack(request.clone(), b"not-json".to_vec())
        )
        .await,
        400
    );
    let mut duplicate = client
        .post(format!("{}/webhooks/slack/hitl-demo", server.origin))
        .body(request.body);
    for (name, value) in request.headers {
        duplicate = duplicate.header(name, value);
    }
    assert_eq!(
        duplicate
            .header("x-slack-signature", "duplicate")
            .send()
            .await
            .unwrap()
            .status(),
        400
    );

    assert_eq!(
        client
            .put(format!("{}/webhooks/slack/hitl-demo", server.origin))
            .send()
            .await
            .unwrap()
            .status(),
        405
    );
    assert_eq!(
        client
            .post(format!("{}/webhooks/slack/hitl-demo", server.origin))
            .body(vec![b'x'; channelkit::MAX_WEBHOOK_BYTES + 1])
            .send()
            .await
            .unwrap()
            .status(),
        413
    );
    assert_eq!(host.database.counts().unwrap().len(), 0);
    assert!(mock.sends.lock().unwrap().is_empty());
}
#[tokio::test]
async fn sqlite_failure_and_capacity_return_non_success_without_losing_retry() {
    let (_mock, directory, host, server, client) = setup(Limits { events: 1, runs: 1 }).await;
    let blocker = rusqlite::Connection::open(directory.join("host.sqlite")).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let first = demo::message(Provider::Slack, 1).unwrap();
    assert_eq!(
        post(&client, &server, Provider::Slack, first.clone()).await,
        503
    );
    for path in ["/status", "/runs", "/runs/missing"] {
        assert_eq!(
            client
                .get(format!("{}{path}", server.origin))
                .bearer_auth(demo::ADMIN_TOKEN)
                .send()
                .await
                .unwrap()
                .status(),
            503
        );
    }
    blocker.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        post(&client, &server, Provider::Slack, first.clone()).await,
        200
    );
    assert_eq!(
        post(&client, &server, Provider::Slack, first.clone()).await,
        200
    );
    assert_eq!(
        post(
            &client,
            &server,
            Provider::Slack,
            demo::message(Provider::Slack, 2).unwrap()
        )
        .await,
        503
    );
    assert_eq!(host.database.counts().unwrap()["pending"], 1);
    let request = first;
    let mut changed: Value = serde_json::from_slice(&request.body).unwrap();
    changed["event"]["text"] = json!("changed");
    assert_eq!(
        post(
            &client,
            &server,
            Provider::Slack,
            resign_slack(request, changed.to_string().into_bytes())
        )
        .await,
        409
    );
    let mut conflict = host.database.pending().unwrap().remove(0).event;
    if let EventKind::Message(message) = &mut conflict.kind {
        message.text = "changed".into();
    }
    assert!(matches!(
        host.database
            .enqueue(Provider::Slack, "hitl-demo", &[conflict], fixtures::now()),
        Err(Error::Conflict)
    ));
}
#[test]
fn sqlite_inbox_batches_rollback_and_namespace_deduplication() {
    let directory = demo::directory("batch");
    let db = Database::open(&directory, Limits { events: 1, runs: 1 }).unwrap();
    let one = event(Provider::Slack, 1);
    let two = event(Provider::Slack, 2);
    assert!(matches!(
        db.enqueue(Provider::Slack, "hitl-demo", &[one.clone(), two], 1000),
        Err(Error::Capacity)
    ));
    assert!(db.counts().unwrap().is_empty());
    assert_eq!(
        db.enqueue(
            Provider::Slack,
            "hitl-demo",
            std::slice::from_ref(&one),
            1000
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.enqueue(
            Provider::Slack,
            "hitl-demo",
            std::slice::from_ref(&one),
            1001
        )
        .unwrap(),
        0
    );
    assert_eq!(db.pending().unwrap()[0].accepted_at, 1000);
    assert!(
        db.enqueue(Provider::Slack, "hitl-demo", &vec![one.clone(); 65], 1000)
            .is_err()
    );
    assert!(db.finish_event(1, "not-a-state").is_err());
    let directory = demo::directory("scope");
    let db = Database::open(&directory, Limits::default()).unwrap();
    assert_eq!(
        db.enqueue(Provider::Slack, "first", std::slice::from_ref(&one), 1000)
            .unwrap(),
        1
    );
    assert_eq!(
        db.enqueue(Provider::Slack, "second", &[one], 1000).unwrap(),
        1
    );
    assert!(
        db.enqueue(
            Provider::Slack,
            "first",
            &[event(Provider::Slack, 9)],
            u64::MAX
        )
        .is_err()
    );
    assert_eq!(db.counts().unwrap()["pending"], 2);
    let mut oversized = event(Provider::Slack, 10);
    if let EventKind::Message(message) = &mut oversized.kind {
        message.text = "x".repeat(channelkit_webhook_service::store::MAX_RECORD_BYTES);
    }
    assert!(matches!(
        db.enqueue(Provider::Slack, "first", &[oversized], 1000),
        Err(Error::Capacity)
    ));
    assert_eq!(db.counts().unwrap()["pending"], 2);
}
#[tokio::test]
async fn failed_or_ambiguous_send_blocks_without_automatic_repetition() {
    let (mock, _directory, host, server, client) = setup(Limits::default()).await;
    mock.status.store(503, Ordering::Relaxed);
    assert_eq!(
        post(
            &client,
            &server,
            Provider::Slack,
            demo::message(Provider::Slack, 1).unwrap()
        )
        .await,
        200
    );
    host.tick().await.unwrap();
    let run = host.database.runs().unwrap().remove(0);
    assert!(run.blocked);
    assert_eq!(run.phase, "SendingApproval");
    assert!(run.error.is_some());
    assert_eq!(mock.sends.lock().unwrap().len(), 1);
    for _ in 0..3 {
        host.tick().await.unwrap();
    }
    assert_eq!(mock.sends.lock().unwrap().len(), 1);
}
#[tokio::test]
async fn expired_queued_input_does_not_gain_a_new_deadline_after_restart() {
    let (mock, _directory, host, server, client) = setup(Limits::default()).await;
    let clock = Arc::new(AtomicU64::new(1000));
    let counter = clock.clone();
    let host = host.clock(Arc::new(move || counter.load(Ordering::Relaxed)));
    let server2 = Server::start(&host).await;
    assert_eq!(
        post(
            &client,
            &server2,
            Provider::Slack,
            demo::message(Provider::Slack, 1).unwrap()
        )
        .await,
        200
    );
    clock.store(1000 + 86400, Ordering::Relaxed);
    host.tick().await.unwrap();
    assert_eq!(host.database.runs().unwrap()[0].phase, "Expired");
    assert!(mock.sends.lock().unwrap().is_empty());
    drop(server);
}
#[tokio::test]
async fn waiting_deadline_denial_and_closed_whatsapp_window_are_persisted() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let (mock, _dir, host, server, client) = setup(Limits::default()).await;
        post(
            &client,
            &server,
            provider,
            demo::message(provider, 1).unwrap(),
        )
        .await;
        host.tick().await.unwrap();
        let run = host.database.runs().unwrap().remove(0);
        let request = demo::decision(&run.snapshot, false, &run.snapshot.allowed_actor, 1).unwrap();
        assert_eq!(post(&client, &server, provider, request).await, 200);
        host.tick().await.unwrap();
        assert_eq!(host.database.runs().unwrap()[0].phase, "Complete");
        let sends = mock.sends.lock().unwrap();
        assert!(sends[1].to_string().contains("Denied"));
        assert!(!sends[1].to_string().contains("Prepared update for"));
    }
    let (mock, _dir, host, server, client) = setup(Limits::default()).await;
    post(
        &client,
        &server,
        Provider::Slack,
        demo::message(Provider::Slack, 1).unwrap(),
    )
    .await;
    host.tick().await.unwrap();
    let expires = host.database.runs().unwrap()[0].snapshot.expires_at;
    let host = host.clock(Arc::new(move || expires));
    host.tick().await.unwrap();
    assert_eq!(host.database.runs().unwrap()[0].phase, "Expired");
    assert_eq!(mock.sends.lock().unwrap().len(), 1);
    let (mock, _dir, host, server, client) = setup(Limits::default()).await;
    post(
        &client,
        &server,
        Provider::Whatsapp,
        demo::message(Provider::Whatsapp, 1).unwrap(),
    )
    .await;
    host.tick().await.unwrap();
    let waiting = host.database.runs().unwrap().remove(0);
    let checkpoint = host.database.checkpoint(waiting.id);
    let snapshot = checkpoint.load().unwrap().unwrap();
    let request = demo::decision(&snapshot, true, &snapshot.allowed_actor, 1).unwrap();
    let binding = demo::bindings(&mock.origin, false)
        .unwrap()
        .into_iter()
        .find(|b| b.adapter.provider() == Provider::Whatsapp)
        .unwrap();
    let event = binding.adapter.receive(&request).unwrap().events.remove(0);
    channelkit_hitl::accept_decision(&checkpoint, event, fixtures::now()).unwrap();
    let future = fixtures::now() + 86401;
    let host = host.clock(Arc::new(move || future));
    host.tick().await.unwrap();
    let run = host.database.runs().unwrap().remove(0);
    assert_eq!(run.phase, "Approved");
    assert!(run.blocked);
    assert!(run.snapshot.decision.is_some());
    assert_eq!(mock.sends.lock().unwrap().len(), 1);
}
#[test]
fn database_ownership_schema_and_checkpoint_invariants_are_enforced() {
    let directory = demo::directory("ownership");
    let db = Database::open(&directory, Limits::default()).unwrap();
    assert!(matches!(
        Database::open(&directory, Limits::default()),
        Err(Error::Owned)
    ));
    let input = event(Provider::Slack, 1);
    let EventKind::Message(source) = &input.kind else {
        panic!()
    };
    let id = Database::workflow_id(&source.reference).unwrap();
    let checkpoint = db.checkpoint(id);
    let snapshot = channelkit_hitl::accept_message(&checkpoint, input, "approver", 2000).unwrap();
    assert!(checkpoint.load().unwrap().is_some());
    let mut changed = snapshot.clone();
    changed.allowed_actor = "other".into();
    assert!(checkpoint.save(&changed).is_err());
    let mut invalid = snapshot;
    invalid.draft = Some("x".repeat(channelkit_webhook_service::store::MAX_RECORD_BYTES));
    assert!(checkpoint.save(&invalid).is_err());
    invalid.draft = None;
    invalid.schema = 2;
    assert!(checkpoint.save(&invalid).is_err());
    drop(checkpoint);
    drop(db);
    assert!(Database::open(&directory, Limits::default()).is_ok());
    for (version, table) in [(2, false), (0, true)] {
        let directory = demo::directory("schema");
        std::fs::create_dir_all(&directory).unwrap();
        let connection = rusqlite::Connection::open(directory.join("host.sqlite")).unwrap();
        connection
            .pragma_update(None, "user_version", version)
            .unwrap();
        if table {
            connection
                .execute_batch("CREATE TABLE unrelated(id INTEGER)")
                .unwrap();
        }
        drop(connection);
        assert!(matches!(
            Database::open(&directory, Limits::default()),
            Err(Error::Schema)
        ));
    }
    assert!(Database::open(&demo::directory("limits"), Limits { events: 0, runs: 1 }).is_err());
    let db = Database::open(&demo::directory("run-cap"), Limits { events: 3, runs: 1 }).unwrap();
    for nonce in 1..=2 {
        let input = event(Provider::Slack, nonce);
        let EventKind::Message(source) = &input.kind else {
            panic!()
        };
        let checkpoint = db.checkpoint(Database::workflow_id(&source.reference).unwrap());
        let result = channelkit_hitl::accept_message(&checkpoint, input, "approver", 2000);
        assert_eq!(result.is_ok(), nonce == 1);
    }
}
#[test]
fn configuration_rejects_short_admin_tokens_and_non_loopback_demo_egress() {
    let db = Database::open(&demo::directory("config"), Limits::default()).unwrap();
    assert!(
        Host::new(
            db.clone(),
            demo::bindings("http://127.0.0.1:1", false).unwrap(),
            "short"
        )
        .is_err()
    );
    assert!(Host::new(db.clone(), vec![], demo::ADMIN_TOKEN).is_err());
    let mut bindings = demo::bindings("http://127.0.0.1:1", false).unwrap();
    bindings[0].approver.clear();
    assert!(Host::new(db, bindings, demo::ADMIN_TOKEN).is_err());
    assert!(demo::bindings("https://example.com", false).is_err());
    assert!(demo::bindings("not-a-url", false).is_err());
}
