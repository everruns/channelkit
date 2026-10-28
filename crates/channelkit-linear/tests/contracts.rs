use channelkit::*;
use channelkit_linear::{Activity, Linear};
use channelkit_test_support::{Server, TestToken};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;
fn adapter() -> Linear {
    Linear::new("install", "org", "agent", "synthetic", "secret")
        .unwrap()
        .transport(Arc::new(channelkit::http::ReqwestTransport::new().unwrap()))
        .token_provider(Arc::new(TestToken("synthetic")))
        .clock(Arc::new(|| 1000))
}
fn key(thread: Option<&str>) -> ConversationKey {
    ConversationKey::new(Provider::Linear, "install", "issue", thread.map(Into::into)).unwrap()
}
fn signed(body: Value) -> WebhookRequest {
    let bytes = body.to_string().into_bytes();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
    mac.update(&bytes);
    WebhookRequest::post(bytes).header("linear-signature", hex::encode(mac.finalize().into_bytes()))
}
fn comment(action: &str) -> Value {
    json!({"type":"Comment","action":action,"organizationId":"org","webhookTimestamp":1000000,"actor":{"name":"Human"},"data":{"id":"comment","issueId":"issue","userId":"human","body":"hello"}})
}
fn session(action: &str) -> Value {
    json!({"type":"AgentSessionEvent","action":action,"organizationId":"org","appUserId":"agent","webhookTimestamp":1000000,"promptContext":"Issue context","agentSession":{"id":"session","appUserId":"agent","issue":{"id":"issue"},"creator":{"id":"human"}},"agentActivity":{"id":"activity","user":{"id":"human"},"content":{"body":"continue"}}})
}
fn issue_scope() -> Value {
    json!({"data":{"issue":{"id":"issue","team":{"organization":{"id":"org"}}}}})
}
fn comment_scope() -> Value {
    json!({"data":{"comment":{"id":"comment","issue":{"id":"issue"},"parent":null}}})
}
#[test]
fn signed_comments_and_native_agent_sessions() {
    let adapter = adapter();
    assert_eq!(adapter.provider(), Provider::Linear);
    assert_eq!(adapter.capabilities().history, Support::Unsupported);
    for action in ["create", "update", "remove", "other"] {
        let events = adapter.receive(&signed(comment(action))).unwrap().events;
        assert_eq!(events.len(), usize::from(action != "other"));
    }
    let mut body = comment("create");
    body["data"]["parentId"] = json!("root");
    let output = adapter.receive(&signed(body)).unwrap();
    let EventKind::Message(message) = &output.events[0].kind else {
        panic!()
    };
    assert_eq!(message.reference.conversation, key(Some("comment:root")));
    assert_eq!(message.reply_to.as_deref(), Some("root"));
    for action in ["created", "prompted"] {
        let events = adapter.receive(&signed(session(action))).unwrap().events;
        let EventKind::Message(message) = &events[0].kind else {
            panic!()
        };
        assert!(message.mentioned);
        assert_eq!(message.reference.conversation, key(Some("session:session")));
        assert_eq!(
            message.text,
            if action == "created" {
                "Issue context"
            } else {
                "continue"
            }
        );
    }
    let mut stop = session("prompted");
    stop["agentActivity"]["signal"] = json!("stop");
    assert!(matches!(
        adapter.receive(&signed(stop)).unwrap().events[0].kind,
        EventKind::Control {
            action: Control::Stop,
            ..
        }
    ));
    for kind in ["comment", "session"] {
        let mut body = if kind == "comment" {
            comment("create")
        } else {
            session("prompted")
        };
        if kind == "comment" {
            body["data"]["userId"] = json!("agent");
        } else {
            body["agentActivity"]["user"]["id"] = json!("agent");
        }
        assert!(adapter.receive(&signed(body)).unwrap().events.is_empty());
    }
    let mut unknown = comment("create");
    unknown["type"] = json!("Unknown");
    assert!(adapter.receive(&signed(unknown)).unwrap().events.is_empty());
}
#[test]
fn invalid_signature_timestamp_organization_and_agent_scope() {
    let adapter = adapter();
    let mut request = signed(comment("create"));
    request.body.push(b' ');
    assert!(matches!(
        adapter.receive(&request),
        Err(Error::Authentication)
    ));
    for field in ["organizationId", "webhookTimestamp"] {
        let mut body = comment("create");
        body[field] = Value::Null;
        assert!(adapter.receive(&signed(body)).is_err());
    }
    for timestamp in [0, 1060001, 939999] {
        let mut body = comment("create");
        body["webhookTimestamp"] = json!(timestamp);
        assert!(matches!(
            adapter.receive(&signed(body)),
            Err(Error::Authentication)
        ));
    }
    let mut body = session("created");
    body["appUserId"] = json!("other");
    assert!(matches!(adapter.receive(&signed(body)), Err(Error::Scope)));
    for value in ["", "\n"] {
        assert!(Linear::new("i", "org", "agent", "token", value).is_err());
    }
}
#[tokio::test]
async fn loopback_comment_delivery_crud_reaction_and_scope_queries() {
    let server = Server::start(vec![
        (200, issue_scope()),
        (
            200,
            json!({"data":{"commentCreate":{"success":true,"comment":{"id":"comment"}}}}),
        ),
        (200, issue_scope()),
        (200, issue_scope()),
        (200, comment_scope()),
        (
            200,
            json!({"data":{"commentCreate":{"success":true,"comment":{"id":"child"}}}}),
        ),
        (200, issue_scope()),
        (200, comment_scope()),
        (200, json!({"data":{"commentUpdate":{"success":true}}})),
        (200, issue_scope()),
        (200, comment_scope()),
        (200, json!({"data":{"reactionCreate":{"success":true}}})),
        (200, issue_scope()),
        (200, comment_scope()),
        (200, json!({"data":{"commentDelete":{"success":true}}})),
    ])
    .await;
    let adapter = adapter()
        .personal_token("personal-synthetic")
        .unwrap()
        .api_origin(&server.origin)
        .unwrap();
    let receipt = adapter
        .post(&key(None), Content::Text("top".into()))
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "comment");
    adapter
        .post(
            &key(Some("comment:comment")),
            Content::Markdown("child".into()),
        )
        .await
        .unwrap();
    adapter
        .edit(&receipt.messages[0], Content::Text("edit".into()))
        .await
        .unwrap();
    adapter
        .react(&receipt.messages[0], Some("👍"))
        .await
        .unwrap();
    adapter.delete(&receipt.messages[0]).await.unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 15);
    for request in requests.iter() {
        assert_eq!(request.path, "/graphql");
        assert!(
            request
                .headers
                .contains("authorization: personal-synthetic")
        );
    }
    let input: Value = serde_json::from_slice(&requests[5].body).unwrap();
    assert_eq!(input["variables"]["input"]["parentId"], "comment");
}
#[tokio::test]
async fn loopback_agent_response_thought_elicitation_and_error() {
    let mut responses = vec![];
    for _ in 0..5 {
        responses.extend([(200,issue_scope()),(200,json!({"data":{"agentSession":{"issue":{"id":"issue"}}}})),(200,json!({"data":{"agentActivityCreate":{"success":true,"agentActivity":{"id":"activity"}}}}))]);
    }
    let server = Server::start(responses).await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    let key = key(Some("session:session"));
    for kind in [
        Activity::Thought,
        Activity::Response,
        Activity::Elicitation,
        Activity::Error,
    ] {
        assert_eq!(
            adapter.activity(&key, kind, "text").await.unwrap().messages[0].id,
            "activity:activity"
        );
    }
    adapter
        .post(&key, Content::Text("done".into()))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    let kinds=requests.iter().skip(2).step_by(3).map(|r|serde_json::from_slice::<Value>(&r.body).unwrap()["variables"]["input"]["content"]["type"].clone()).collect::<Vec<_>>();
    assert_eq!(
        kinds,
        vec![
            json!("thought"),
            json!("response"),
            json!("elicitation"),
            json!("error"),
            json!("response")
        ]
    );
}
#[tokio::test]
async fn scope_failures_and_ambiguous_mutations_never_retry() {
    let server=Server::start(vec![
  (200,json!({"data":{"issue":{"id":"issue","team":{"organization":{"id":"other"}}}}})),
  (200,issue_scope()),(200,json!({"data":{"agentSession":{"issue":{"id":"other"}}}})),
  (200,issue_scope()),(200,json!({"data":{"comment":{"id":"comment","issue":{"id":"other"}}}})),
  (200,issue_scope()),(200,json!({"data":{"comment":{"id":"comment","issue":{"id":"issue"},"parent":{"id":"other"}}}})),
  (200,json!({"errors":[{"message":"sensitive"}]})),(200,issue_scope()),(200,json!({"errors":[{"message":"sensitive"}]})),
  (200,issue_scope()),(200,json!({"data":{"commentCreate":{"success":false}}})),
  (200,json!({})),(200,issue_scope()),(200,json!({})),
  (200,issue_scope()),
 ]).await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    assert!(matches!(
        adapter.post(&key(None), Content::Text("x".into())).await,
        Err(Error::Scope)
    ));
    assert!(matches!(
        adapter
            .activity(&key(Some("session:session")), Activity::Response, "x")
            .await,
        Err(Error::Scope)
    ));
    let target = MessageRef {
        conversation: key(None),
        id: "comment".into(),
    };
    assert!(matches!(adapter.delete(&target).await, Err(Error::Scope)));
    let wrong = MessageRef {
        conversation: key(Some("comment:root")),
        ..target.clone()
    };
    assert!(matches!(
        adapter.edit(&wrong, Content::Text("x".into())).await,
        Err(Error::Scope)
    ));
    assert!(matches!(
        adapter.post(&key(None), Content::Text("x".into())).await,
        Err(Error::Rejected { .. })
    ));
    for _ in 0..2 {
        assert!(matches!(
            adapter.post(&key(None), Content::Text("x".into())).await,
            Err(Error::DeliveryUnknown)
        ));
    }
    assert!(matches!(
        adapter.post(&key(None), Content::Text("x".into())).await,
        Err(Error::InvalidResponse)
    ));
    assert!(matches!(
        adapter.post(&key(None), Content::Text("x".into())).await,
        Err(Error::DeliveryUnknown)
    ));
    assert!(
        adapter
            .delete(&MessageRef {
                conversation: key(Some("session:session")),
                ..target.clone()
            })
            .await
            .is_err()
    );
    assert!(adapter.react(&target, None).await.is_err());
    assert!(
        adapter
            .activity(&key(None), Activity::Thought, "x")
            .await
            .is_err()
    );
    for thread in ["bad", "unknown:id", "session:"] {
        assert!(
            adapter
                .post(&key(Some(thread)), Content::Text("x".into()))
                .await
                .is_err()
        );
    }
}

#[test]
fn retry_delivery_metadata_does_not_change_semantic_identity() {
    let adapter = adapter();
    let first = adapter
        .receive(&signed(comment("create")))
        .unwrap()
        .events
        .remove(0);
    let mut retry = comment("create");
    retry["webhookTimestamp"] = json!(1000001);
    retry["webhookId"] = json!("another-endpoint");
    let retry = adapter.receive(&signed(retry)).unwrap().events.remove(0);
    assert_eq!(first.id, retry.id);
    let mut edit = comment("update");
    edit["data"]["body"] = json!("edited");
    assert_ne!(
        adapter.receive(&signed(edit)).unwrap().events[0].id,
        first.id
    );
}

#[tokio::test]
async fn signed_comment_through_coordinator_checks_ownership_and_replies_in_thread() {
    let server = Server::start(vec![
        (200, issue_scope()),
        (200, issue_scope()),
        (200, comment_scope()),
        (
            200,
            json!({"data":{"commentCreate":{"success":true,"comment":{"id":"reply"}}}}),
        ),
    ])
    .await;
    let channels = Channels::builder()
        .adapter(adapter().api_origin(&server.origin).unwrap())
        .on_message(|ctx| async move {
            ctx.thread().post("Agent reply.").await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(Provider::Linear, "install", &signed(comment("create")))
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 0);
    for event in ingress.events {
        assert!(channels.dispatch(event).await.unwrap());
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    let request: Value = serde_json::from_slice(&requests[3].body).unwrap();
    assert_eq!(request["variables"]["input"]["parentId"], "comment");
    assert_eq!(request["variables"]["input"]["body"], "Agent reply.");
}
