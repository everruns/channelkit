use channelkit::*;
use channelkit_web::{Authenticator, Output, OutputKind, Protocol, Sink, Web, WebIdentity};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
struct Auth;
impl Authenticator for Auth {
    fn authenticate(&self, request: &WebhookRequest) -> Result<WebIdentity> {
        if request.header_value("authorization") != Some("synthetic-session") {
            return Err(Error::Authentication);
        }
        Ok(WebIdentity {
            user: "human".into(),
            conversation: "conversation".into(),
        })
    }
}
#[derive(Default)]
struct OutputSink {
    output: Mutex<Vec<Output>>,
    fail: Option<usize>,
}
#[async_trait]
impl Sink for OutputSink {
    async fn emit(&self, output: Output) -> Result<()> {
        let mut rows = self.output.lock().unwrap();
        rows.push(output);
        if self.fail == Some(rows.len()) {
            return Err(Error::Transport);
        }
        Ok(())
    }
}
fn adapter(sink: Arc<OutputSink>) -> Web {
    Web::new("install", Arc::new(Auth), sink).unwrap()
}
fn input() -> WebhookRequest {
    WebhookRequest::post(json!({"id":"conversation","messages":[{"id":"message","role":"user","parts":[{"type":"text","text":"hello"}]}]}).to_string().into_bytes()).header("authorization","synthetic-session")
}
fn key() -> ConversationKey {
    ConversationKey::new(
        Provider::Web,
        "install",
        "human",
        Some("conversation".into()),
    )
    .unwrap()
}
#[tokio::test]
async fn authenticated_input_dispatch_reply_stream_and_sse_end_to_end() {
    let sink = Arc::new(OutputSink::default());
    let web = adapter(sink.clone());
    assert_eq!(web.provider(), Provider::Web);
    assert_eq!(web.capabilities().streaming, Support::Native);
    let channels = Channels::builder()
        .adapter(web)
        .on_direct_message(|ctx| async move {
            ctx.thread()
                .post(format!("echo: {}", ctx.message().text))
                .await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(Provider::Web, "install", &input())
        .unwrap();
    assert_eq!(sink.output.lock().unwrap().len(), 0);
    for event in ingress.events {
        channels.dispatch(event).await.unwrap();
    }
    let rows = sink.output.lock().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].message.conversation, key());
    assert_eq!(rows[1].kind, OutputKind::Delta("echo: hello".into()));
    assert!(matches!(rows[2].kind, OutputKind::Finish));
    for protocol in [Protocol::AiSdk, Protocol::AgUi] {
        for row in rows.iter() {
            let encoded = protocol.encode(row);
            assert!(encoded.starts_with("data: ") && encoded.ends_with("\n\n"));
            for line in encoded.lines().filter(|line| !line.is_empty()) {
                let value: Value =
                    serde_json::from_str(line.strip_prefix("data: ").unwrap()).unwrap();
                assert!(value["type"].is_string());
            }
        }
    }
    assert!(Protocol::AiSdk.encode(&rows[0]).contains("text-start"));
    assert!(Protocol::AiSdk.encode(&rows[2]).contains("text-end"));
}
#[test]
fn ai_sdk_ag_ui_and_actions_use_server_identity_only() {
    let web = adapter(Arc::new(OutputSink::default()));
    let message = web.receive(&input()).unwrap().events.remove(0);
    let EventKind::Message(message) = message.kind else {
        panic!()
    };
    assert_eq!(message.author.id, "human");
    assert_eq!(message.text, "hello");
    assert!(message.direct);
    let ag = WebhookRequest::post(
        json!({"threadId":"conversation","messages":[{"id":"m","role":"user","content":"AG-UI"}]})
            .to_string()
            .into_bytes(),
    )
    .header("authorization", "synthetic-session");
    let EventKind::Message(message) = web.receive(&ag).unwrap().events.remove(0).kind else {
        panic!()
    };
    assert_eq!(message.text, "AG-UI");
    let action=WebhookRequest::post(json!({"id":"conversation","type":"action","eventId":"e","actionId":"approve","messageId":"card","userId":"attacker","value":"yes"}).to_string().into_bytes()).header("authorization","synthetic-session");
    let EventKind::Action(action) = web.receive(&action).unwrap().events.remove(0).kind else {
        panic!()
    };
    assert_eq!(action.actor.id, "human");
    assert_eq!(action.message_id.as_deref(), Some("card"));
}
#[test]
fn authentication_scope_roles_and_unsupported_parts() {
    let web = adapter(Arc::new(OutputSink::default()));
    let mut bad = input();
    bad.headers.clear();
    assert!(matches!(web.receive(&bad), Err(Error::Authentication)));
    let mut body: Value = serde_json::from_slice(&input().body).unwrap();
    for (field, value) in [
        ("id", json!("other")),
        ("id", Value::Null),
        ("messages", json!([])),
        ("messages", json!([{"role":"assistant","id":"m"}])),
        (
            "messages",
            json!([{"role":"user","id":"m","parts":[{"type":"tool-result"}]}]),
        ),
        ("messages", json!([{"role":"user","id":"m"}])),
    ] {
        let saved = body[field].clone();
        body[field] = value;
        let request = WebhookRequest::post(body.to_string().into_bytes())
            .header("authorization", "synthetic-session");
        assert!(web.receive(&request).is_err());
        body[field] = saved;
    }
    assert!(Web::new("", Arc::new(Auth), Arc::new(OutputSink::default())).is_err());
}
#[tokio::test]
async fn native_stream_failure_cancellation_and_partial_receipts() {
    for failure in [Some(1), Some(2), Some(3), None] {
        let sink = Arc::new(OutputSink {
            output: Mutex::new(vec![]),
            fail: failure,
        });
        let web = adapter(sink.clone());
        let result = web.post(&key(), Content::Text("hello".into())).await;
        match failure {
            Some(1) => assert!(matches!(result, Err(Error::DeliveryUnknown))),
            Some(_) => {
                let Err(Error::PartialDelivery { confirmed, .. }) = result else {
                    panic!()
                };
                assert_eq!(confirmed.len(), 1);
                let rows = sink.output.lock().unwrap();
                assert_eq!(confirmed[0], rows[0].message);
                assert_eq!(rows.last().unwrap().kind, OutputKind::Error);
                for protocol in [Protocol::AiSdk, Protocol::AgUi] {
                    assert!(protocol.encode(rows.last().unwrap()).contains("failed"));
                }
            }
            None => assert!(result.is_ok()),
        }
    }
    let sink = Arc::new(OutputSink::default());
    let web = adapter(sink.clone());
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        web.stream(&key(), Box::pin(futures_util::stream::empty()), cancel)
            .await,
        Err(Error::Cancelled)
    ));
    assert!(sink.output.lock().unwrap().is_empty());
    let source = Box::pin(futures_util::stream::iter([
        Ok("partial".into()),
        Err(Error::Transport),
    ]));
    assert!(matches!(
        web.stream(&key(), source, CancellationToken::new()).await,
        Err(Error::PartialDelivery { .. })
    ));
    let source = Box::pin(futures_util::stream::iter([Ok(
        "x".repeat(MAX_OUTPUT_BYTES + 1)
    )]));
    assert!(matches!(
        web.stream(&key(), source, CancellationToken::new()).await,
        Err(Error::PartialDelivery { .. })
    ));
    for target in [
        ConversationKey {
            thread: None,
            ..key()
        },
        ConversationKey {
            provider: Provider::Slack,
            ..key()
        },
    ] {
        assert!(web.post(&target, Content::Text("x".into())).await.is_err());
    }
    assert!(
        web.react(
            &MessageRef {
                conversation: key(),
                id: "m".into()
            },
            Some("👍")
        )
        .await
        .is_err()
    );
    let first = web.post(&key(), Content::Text("one".into())).await.unwrap();
    let second = web.post(&key(), Content::Text("two".into())).await.unwrap();
    assert_ne!(first.messages[0].id, second.messages[0].id);
}

#[tokio::test]
async fn structured_ui_requires_opt_in_and_emits_one_data_event() {
    let sink = Arc::new(OutputSink::default());
    let web = adapter(sink.clone());
    let ui = Ui::builder()
        .actions([UiButton::new("accept", "Accept")])
        .build()
        .unwrap();
    assert!(
        web.post_ui_with_policy(&key(), ui.clone(), UiPolicy::RequireInteractive)
            .await
            .is_err()
    );
    assert!(sink.output.lock().unwrap().is_empty());
    let receipt = web
        .with_ui()
        .post_ui_with_policy(&key(), ui.clone(), UiPolicy::RequireNative)
        .await
        .unwrap();
    let rows = sink.output.lock().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].message, receipt.messages[0]);
    assert_eq!(rows[0].kind, OutputKind::Ui(ui));
    assert!(Protocol::AiSdk.encode(&rows[0]).contains("data-channelkit"));
    assert!(Protocol::AgUi.encode(&rows[0]).contains("channelkit.ui"));
}

#[tokio::test]
async fn progress_replaces_the_same_web_data_part() {
    let sink = Arc::new(OutputSink::default());
    let web = adapter(sink.clone()).with_ui();
    let ui = |percent| Ui::builder().progress("Publish", percent).build().unwrap();
    let receipt = web.post(&key(), ui(25).into()).await.unwrap();
    web.update_ui(&receipt.messages[0], ui(75)).await.unwrap();
    let output = sink.output.lock().unwrap();
    assert_eq!(output[0].message, output[1].message);
    assert_eq!(output[1].kind, OutputKind::Ui(ui(75)));
}
