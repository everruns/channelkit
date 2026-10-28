use channelkit::*;
use channelkit_github::GitHub;
use channelkit_test_support::{Server, TestToken};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
fn adapter() -> GitHub {
    GitHub::new("install", "owner/repo", "synthetic", "secret", "agent")
        .unwrap()
        .transport(Arc::new(channelkit::http::ReqwestTransport::new().unwrap()))
        .token_provider(Arc::new(TestToken("synthetic")))
}
fn key(thread: &str) -> ConversationKey {
    ConversationKey::new(
        Provider::Github,
        "install",
        "owner/repo",
        Some(thread.into()),
    )
    .unwrap()
}
fn comment(id: u64) -> Value {
    json!({"id":id,"body":"@agent hello","user":{"id":10,"login":"human","type":"User"},"issue_url":"https://api.github.com/repos/owner/repo/issues/12"})
}
fn signed(body: Value, event: &str) -> WebhookRequest {
    let body = body.to_string().into_bytes();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
    mac.update(&body);
    WebhookRequest::post(body)
        .header(
            "x-hub-signature-256",
            format!("sha256={}", hex::encode(mac.finalize().into_bytes())),
        )
        .header("x-github-event", event)
}
fn payload(action: &str) -> Value {
    json!({"action":action,"repository":{"full_name":"owner/repo"},"installation":{"id":7},"issue":{"number":12},"comment":comment(20)})
}
#[test]
fn authenticated_ingress_scope_lifecycle_and_dedup() {
    let adapter = adapter().app_installation(7);
    assert_eq!(adapter.provider(), Provider::Github);
    assert_eq!(adapter.capabilities().typing, Support::Unsupported);
    for action in ["created", "edited", "deleted", "other"] {
        let input = signed(payload(action), "issue_comment");
        let output = adapter.receive(&input).unwrap();
        assert_eq!(output.events.len(), usize::from(action != "other"));
        if action == "created" {
            let EventKind::Message(message) = &output.events[0].kind else {
                panic!()
            };
            assert!(message.mentioned);
            assert_eq!(message.reference.id, "comment:20");
            assert_eq!(message.reference.conversation, key("issue:12"));
        }
    }
    let mut body = payload("created");
    body["pull_request"] = json!({"number":12});
    body["comment"]["in_reply_to_id"] = json!(19);
    let output = adapter
        .receive(&signed(body, "pull_request_review_comment"))
        .unwrap();
    let EventKind::Message(message) = &output.events[0].kind else {
        panic!()
    };
    assert_eq!(message.reference.id, "review:20");
    assert_eq!(message.reference.conversation, key("review:12:19"));
    let mut request = signed(payload("created"), "issue_comment");
    let id = adapter.receive(&request).unwrap().events[0].id.clone();
    request = request.header("x-github-delivery", "attacker-changed");
    assert_eq!(adapter.receive(&request).unwrap().events[0].id, id);
    request.body.push(b' ');
    assert!(matches!(
        adapter.receive(&request),
        Err(Error::Authentication)
    ));
    assert!(
        adapter
            .receive(&WebhookRequest::post(b"{}".to_vec()))
            .is_err()
    );
    for field in ["repository", "installation"] {
        let mut body = payload("created");
        body[field] = Value::Null;
        assert!(matches!(
            adapter.receive(&signed(body, "issue_comment")),
            Err(Error::Scope)
        ));
    }
    for user in [
        json!({"id":1,"login":"agent","type":"User"}),
        json!({"id":1,"login":"another","type":"Bot"}),
    ] {
        let mut body = payload("created");
        body["comment"]["user"] = user;
        assert!(
            adapter
                .receive(&signed(body, "issue_comment"))
                .unwrap()
                .events
                .is_empty()
        );
    }
    assert!(
        adapter
            .receive(&signed(payload("created"), "push"))
            .unwrap()
            .events
            .is_empty()
    );
    let mut input = signed(payload("created"), "issue_comment");
    input.headers.remove("x-github-event");
    assert!(adapter.receive(&input).is_err());
}
#[tokio::test]
async fn loopback_comment_crud_reactions_history_and_review_replies() {
    let server = Server::start(vec![
        (201, json!({"id":20})),
        (200, comment(20)),
        (200, json!({})),
        (200, comment(20)),
        (201, json!({"id":1})),
        (200, comment(20)),
        (204, Value::Null),
        (200, comment(20)),
        (204, Value::Null),
        (200, json!([comment(20)])),
        (201, json!({"id":21})),
    ])
    .await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    let receipt = adapter
        .post(&key("issue:12"), Content::Markdown("hello".into()))
        .await
        .unwrap();
    let target = &receipt.messages[0];
    assert_eq!(target.id, "comment:20");
    adapter
        .edit(target, Content::Text("edited".into()))
        .await
        .unwrap();
    adapter.react(target, Some("👍")).await.unwrap();
    adapter.remove_reaction(target, "1").await.unwrap();
    adapter.delete(target).await.unwrap();
    let page = adapter.history(&key("issue:12"), None, 10).await.unwrap();
    assert!(page.native && page.complete);
    assert_eq!(page.messages[0].reference.id, "comment:20");
    let receipt = adapter
        .post(&key("review:12:19"), Content::Text("review".into()))
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "review:21");
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 11);
    assert_eq!(requests[0].path, "/repos/owner/repo/issues/12/comments");
    assert_eq!(
        requests[10].path,
        "/repos/owner/repo/pulls/12/comments/19/replies"
    );
    assert!(
        requests[0]
            .headers
            .contains("x-github-api-version: 2026-03-10")
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[4].body).unwrap()["content"],
        "+1"
    );
}
#[tokio::test]
async fn review_scoping_and_invalid_operations() {
    let mut review = comment(20);
    review.as_object_mut().unwrap().remove("issue_url");
    review["pull_request_url"] = json!("https://api.github.com/repos/owner/repo/pulls/12");
    review["in_reply_to_id"] = json!(19);
    let mut other = review.clone();
    other["id"] = json!(30);
    other["in_reply_to_id"] = Value::Null;
    let server = Server::start(vec![
        (200, review.clone()),
        (200, json!({})),
        (200, json!([review.clone(), other])),
        (200, review.clone()),
        (200, json!({})),
        (200, review),
    ])
    .await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    let target = MessageRef {
        conversation: key("review:12:19"),
        id: "review:20".into(),
    };
    adapter
        .edit(&target, Content::Text("edit".into()))
        .await
        .unwrap();
    assert_eq!(
        adapter
            .history(&target.conversation, Some("2"), 1)
            .await
            .unwrap()
            .messages
            .len(),
        1
    );
    adapter.react(&target, Some("heart")).await.unwrap();
    let wrong = MessageRef {
        conversation: key("review:99:999"),
        ..target.clone()
    };
    assert!(matches!(adapter.delete(&wrong).await, Err(Error::Scope)));
    for thread in ["bad", "issue:bad", "review:12:bad"] {
        assert!(
            adapter
                .post(&key(thread), Content::Text("text".into()))
                .await
                .is_err()
        );
    }
    for id in ["20", "comment:20", "review:bad"] {
        assert!(
            adapter
                .delete(&MessageRef {
                    id: id.into(),
                    ..target.clone()
                })
                .await
                .is_err()
        );
    }
    assert!(adapter.react(&target, None).await.is_err());
    assert!(adapter.react(&target, Some("not-an-emoji")).await.is_err());
    assert!(adapter.remove_reaction(&target, "invalid").await.is_err());
    for method in ["post", "edit"] {
        let content = Content::Text("x".repeat(65537));
        let result = if method == "post" {
            adapter
                .post(&target.conversation, content)
                .await
                .map(|_| ())
        } else {
            adapter.edit(&target, content).await
        };
        assert!(result.is_err());
    }
    let wrong = ConversationKey {
        channel: "other/repo".into(),
        ..key("issue:12")
    };
    assert!(
        adapter
            .post(&wrong, Content::Text("x".into()))
            .await
            .is_err()
    );
    for repo in ["", "a", "a/b/c", "a/..", "a/", "a/b?c"] {
        assert!(GitHub::new("i", repo, "t", "s", "b").is_err());
    }
    assert!(GitHub::new("i", "a/b", "t", "", "b").is_err());
}
#[tokio::test]
async fn cross_issue_mutations_and_ambiguous_delivery() {
    let server = Server::start(vec![
        (200, comment(20)),
        (503, json!({"secret":"must not escape"})),
        (200, json!({})),
    ])
    .await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    let target = MessageRef {
        conversation: key("issue:99"),
        id: "comment:20".into(),
    };
    assert!(matches!(adapter.delete(&target).await, Err(Error::Scope)));
    assert!(matches!(
        adapter
            .post(&key("issue:12"), Content::Text("x".into()))
            .await,
        Err(Error::DeliveryUnknown)
    ));
    assert!(matches!(
        adapter
            .post(&key("issue:12"), Content::Text("x".into()))
            .await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 3);
}

use std::sync::Arc;

#[test]
fn environment_constructor_is_tested_in_an_isolated_process() {
    if std::env::var_os("CHANNELKIT_GITHUB_ENV_CHILD").is_some() {
        let adapter = GitHub::from_env("environment").unwrap();
        assert_eq!(adapter.installation(), "environment");
        return;
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "environment_constructor_is_tested_in_an_isolated_process",
        ])
        .env_clear()
        .env(
            "LLVM_PROFILE_FILE",
            std::env::var("LLVM_PROFILE_FILE")
                .unwrap_or_else(|_| "/tmp/channelkit-child-%p.profraw".into()),
        )
        .env("CHANNELKIT_GITHUB_ENV_CHILD", "1")
        .env("GITHUB_REPOSITORY", "owner/repo")
        .env("GITHUB_TOKEN", "synthetic")
        .env("GITHUB_WEBHOOK_SECRET", "synthetic")
        .env("GITHUB_BOT_USERNAME", "agent")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[tokio::test]
async fn signed_comment_through_coordinator_posts_to_the_authenticated_issue() {
    let server = Server::start(vec![(201, json!({"id":21}))]).await;
    let channels = Channels::builder()
        .adapter(adapter().api_origin(&server.origin).unwrap())
        .on_new_mention(|ctx| async move {
            ctx.thread().post("Agent reply.").await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(
            Provider::Github,
            "install",
            &signed(payload("created"), "issue_comment"),
        )
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 0);
    for event in ingress.events {
        assert!(channels.dispatch(event).await.unwrap());
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/repos/owner/repo/issues/12/comments");
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap()["body"],
        "Agent reply."
    );
}
