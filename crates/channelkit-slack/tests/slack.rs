use channelkit::*;
use channelkit_slack::{Clock, Slack};
use channelkit_test_support::Server;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;
struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> u64 {
        1000
    }
}
fn adapter() -> Slack {
    Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
        .unwrap()
        .clock(Arc::new(FixedClock))
}
fn sign(bytes: Vec<u8>, time: &str) -> WebhookRequest {
    let mut mac = Hmac::<Sha256>::new_from_slice(b"synthetic-secret").unwrap();
    mac.update(format!("v0:{time}:").as_bytes());
    mac.update(&bytes);
    let digest = hex::encode(mac.finalize().into_bytes());
    WebhookRequest::post(bytes)
        .header("x-slack-request-timestamp", time)
        .header("x-slack-signature", format!("v0={digest}"))
}
fn request(value: Value) -> WebhookRequest {
    sign(value.to_string().into_bytes(), "1000")
}
fn event(value: Value) -> WebhookRequest {
    request(json!({"type":"event_callback","team_id":"T1","event_id":"E1","event":value}))
}
fn key() -> ConversationKey {
    ConversationKey::new(Provider::Slack, "install", "C1", Some("1000.001".into())).unwrap()
}

#[test]
fn signature_and_challenge_boundaries() {
    let slack = adapter();
    let value = json!({"type":"url_verification","challenge":"challenge"});
    let signed = request(value.clone());
    assert_eq!(
        slack.receive(&signed).unwrap().response.body,
        br#"{"challenge":"challenge"}"#
    );
    for time in ["699", "1301", "-1", "bad", ""] {
        assert!(
            slack
                .receive(&sign(value.to_string().into_bytes(), time))
                .is_err()
        );
    }
    for time in ["700", "1300"] {
        assert!(
            slack
                .receive(&sign(value.to_string().into_bytes(), time))
                .is_ok()
        );
    }
    let mut changed = signed.clone();
    changed.body.push(b' ');
    assert!(matches!(
        slack.receive(&changed),
        Err(Error::Authentication)
    ));
    let mut invalid = signed.clone();
    invalid
        .headers
        .insert("x-slack-signature".into(), "v0=zz".into());
    assert!(slack.receive(&invalid).is_err());
    let oversized = sign(vec![b'a'; MAX_WEBHOOK_BYTES + 1], "1000");
    assert!(matches!(slack.receive(&oversized), Err(Error::Capacity(_))));
    assert!(
        slack
            .receive(&WebhookRequest::post(b"{}".to_vec()))
            .is_err()
    );
    assert!(slack.receive(&sign(b"not-json".to_vec(), "1000")).is_err());
    let mut wrong_method = signed;
    wrong_method.method = "GET".into();
    assert!(slack.receive(&wrong_method).is_err());
}
#[test]
fn normalized_messages_reactions_and_scope() {
    let slack = adapter();
    let ingress = slack
        .receive(&event(
            json!({"type":"app_mention","channel":"C1","user":"U1","ts":"1000.001","text":"hello"}),
        ))
        .unwrap();
    match &ingress.events[0].kind {
        EventKind::Message(message) => {
            assert!(message.mentioned);
            assert_eq!(message.reference.conversation, key());
            assert_eq!(message.author.id, "U1");
        }
        _ => panic!(),
    }
    let normal = slack
        .receive(&event(
            json!({"type":"message","channel":"C1","user":"U1","ts":"1000.001","text":"hello"}),
        ))
        .unwrap();
    assert_eq!(ingress.events[0].id, normal.events[0].id);
    for payload in [
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","text":"bot","bot_id":"B1"}),
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","text":"","subtype":"channel_join"}),
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","text":""}),
    ] {
        assert!(slack.receive(&event(payload)).unwrap().events.is_empty());
    }
    let attached=slack.receive(&event(json!({"type":"message","channel":"D1","user":"U1","ts":"1","files":[{"id":"F1","mimetype":"image/png","size":5}]}))).unwrap();
    match &attached.events[0].kind {
        EventKind::Message(m) => {
            assert!(m.direct);
            assert_eq!(m.attachments.len(), 1);
        }
        _ => panic!(),
    }
    for kind in ["reaction_added", "reaction_removed"] {
        let ingress=slack.receive(&event(json!({"type":kind,"user":"U1","reaction":"heart","item":{"type":"message","channel":"C1","ts":"1"}}))).unwrap();
        assert!(matches!(ingress.events[0].kind, EventKind::Reaction(_)));
    }
    assert!(
        slack
            .receive(&request(
                json!({"type":"event_callback","team_id":"T2","event":{"type":"message"}})
            ))
            .is_err()
    );
    assert!(
        slack
            .receive(&event(
                json!({"type":"message","channel":"C1","ts":"1","text":"x"})
            ))
            .is_err()
    );
    assert!(
        slack
            .receive(&event(json!({"type":"unknown"})))
            .unwrap()
            .events
            .is_empty()
    );
}
#[test]
fn signed_forms_commands_actions_and_controls() {
    let slack = adapter();
    let form = "team_id=T1&command=%2Fhelp&channel_id=C1&user_id=U1&trigger_id=123&text=hello";
    let command = slack
        .receive(
            &sign(form.as_bytes().to_vec(), "1000")
                .header("content-type", "application/x-www-form-urlencoded"),
        )
        .unwrap();
    assert!(matches!(&command.events[0].kind,EventKind::Command(c)if c.command=="/help"));
    let value = json!({"type":"block_actions","team":{"id":"T1"},"user":{"id":"U1"},"channel":{"id":"C1"},"message":{"ts":"1"},"actions":[{"action_id":"approve","action_ts":"2","value":"yes"}]});
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("payload", &value.to_string())
        .finish();
    assert!(matches!(
        slack
            .receive(
                &sign(form.into_bytes(), "1000")
                    .header("content-type", "application/x-www-form-urlencoded")
            )
            .unwrap()
            .events[0]
            .kind,
        EventKind::Action(_)
    ));
    for kind in [
        "agent_session_stopped",
        "agent_session_title_changed",
        "app_context_changed",
    ] {
        assert!(matches!(slack.receive(&event(json!({"type":kind,"user":"U1","assistant_thread":{"channel_id":"D1","thread_ts":"1","context":{"channel_id":"C2"}},"title":"Hello"}))).unwrap().events[0].kind,EventKind::Control{..}));
    }
    assert!(slack.manifest("http://evil.invalid/hook").is_err());
    assert!(slack.manifest("https://example.com/hook").is_ok());
}
#[tokio::test]
async fn signed_webhook_to_real_http_reply_and_reaction() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2.000"})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let channels = Channels::builder()
        .adapter(slack.clone())
        .on_new_mention(|ctx| async move {
            ctx.thread().subscribe().await?;
            let sent = ctx
                .thread()
                .post(Content::Markdown("**Hello**".into()))
                .await?;
            sent.like().await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress=channels.receive(Provider::Slack,"install",&event(json!({"type":"app_mention","channel":"C1","user":"U1","ts":"1000.001","text":"hello"}))).unwrap();
    assert_eq!(ingress.response.status, 200);
    channels.dispatch(ingress.events[0].clone()).await.unwrap();
    slack
        .remove_reaction(
            &MessageRef {
                conversation: key(),
                id: "2.000".into(),
            },
            "thumbsup",
        )
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].path, "/chat.postMessage");
    let payload: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(payload["thread_ts"], "1000.001");
    assert_eq!(payload["blocks"][0]["type"], "markdown");
    assert_eq!(requests[1].path, "/reactions.add");
    assert_eq!(requests[2].path, "/reactions.remove");
}
#[tokio::test]
async fn provider_errors_are_typed_and_side_effects_not_retried() {
    for (status, body, expected) in [
        (200, json!({"ok":false,"error":"missing_scope"}), "rejected"),
        (429, json!({}), "limited"),
        (503, json!({}), "unknown"),
        (200, json!({"ok":true}), "unknown"),
    ] {
        let server = Server::start(vec![(status, body)]).await;
        let slack = adapter().api_origin(&server.origin).unwrap();
        let error = slack
            .post(&key(), Content::from("hello"))
            .await
            .err()
            .unwrap();
        match (expected, error) {
            ("rejected", Error::Rejected { code }) => assert_eq!(code, "missing_scope"),
            ("limited", Error::RateLimited { .. }) | ("unknown", Error::DeliveryUnknown) => {}
            _ => panic!("wrong classification"),
        };
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
    let server = Server::start(vec![(200, json!({"ok":false,"error":"already_reacted"}))]).await;
    adapter()
        .api_origin(&server.origin)
        .unwrap()
        .react(
            &MessageRef {
                conversation: key(),
                id: "1".into(),
            },
            Some("eyes"),
        )
        .await
        .unwrap();
    let wrong = ConversationKey::new(Provider::Slack, "other", "C1", None).unwrap();
    assert!(matches!(
        adapter().post(&wrong, Content::from("hello")).await,
        Err(Error::Scope)
    ));
}
#[tokio::test]
async fn split_receipts_cards_history_and_user_lookup() {
    let server=Server::start(vec![(200,json!({"ok":true,"ts":"1"})),(200,json!({"ok":true,"ts":"2"})),(200,json!({"ok":true,"ts":"3"})),(200,json!({"ok":true,"messages":[{"ts":"1","user":"U1","text":"old"}],"response_metadata":{"next_cursor":"next"}})),(200,json!({"ok":true,"user":{"id":"U1","profile":{"display_name":"Alice"},"is_bot":false}}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let receipt = slack
        .post(&key(), Content::from("x".repeat(4001)))
        .await
        .unwrap();
    assert_eq!(receipt.messages.len(), 2);
    let card = card! {title:"Next",body:"Choose",actions:[Button::new("yes","Yes")],}.unwrap();
    slack.post(&key(), card.into()).await.unwrap();
    let history = slack.history(&key(), None, 15).await.unwrap();
    assert!(!history.complete);
    assert_eq!(history.next_cursor.as_deref(), Some("next"));
    assert_eq!(history.messages.len(), 1);
    assert_eq!(
        slack
            .lookup_user("U1")
            .await
            .unwrap()
            .display_name
            .as_deref(),
        Some("Alice")
    );
    assert!(slack.history(&key(), None, 0).await.is_err());
}
#[tokio::test]
async fn native_stream_stop_on_success_and_cancellation() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"stream"})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let target = ConversationKey::new(Provider::Slack, "install", "D1", Some("1".into())).unwrap();
    let stream = Box::pin(futures_util::stream::iter([Ok("hello".into())]));
    slack
        .stream(&target, stream, CancellationToken::new())
        .await
        .unwrap();
    let paths = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(|r| r.path.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "/chat.startStream",
            "/chat.appendStream",
            "/chat.stopStream"
        ]
    );
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"stream"})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(
        slack
            .stream(&target, Box::pin(futures_util::stream::pending()), cancel)
            .await,
        Err(Error::Cancelled)
    ));
    assert!(server.requests.lock().unwrap().is_empty());
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"stream"})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let stream = Box::pin(futures_util::stream::iter([Err(Error::Cancelled)]));
    match slack
        .stream(&target, stream, CancellationToken::new())
        .await
    {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "stream");
            assert!(matches!(*source, Error::Cancelled));
        }
        _ => panic!("accepted stream reference must survive failure"),
    }
    assert_eq!(server.requests.lock().unwrap()[1].path, "/chat.stopStream");
}
#[tokio::test]
async fn partial_delivery_reports_confirmed_references() {
    let server = Server::start(vec![(200, json!({"ok":true,"ts":"1"})), (503, json!({}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    match slack.post(&key(), Content::from("x".repeat(4001))).await {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "1");
            assert!(matches!(*source, Error::DeliveryUnknown));
        }
        _ => panic!("missing partial outcome"),
    }
}

struct QueueTransport {
    responses: std::sync::Mutex<
        std::collections::VecDeque<channelkit::Result<channelkit::http::Response>>,
    >,
    paths: std::sync::Mutex<Vec<String>>,
    requests: std::sync::Mutex<Vec<channelkit::http::Request>>,
}
#[async_trait]
impl channelkit::http::Transport for QueueTransport {
    async fn execute(
        &self,
        request: channelkit::http::Request,
    ) -> Result<channelkit::http::Response> {
        self.paths.lock().unwrap().push(request.url.clone());
        self.requests.lock().unwrap().push(request);
        self.responses.lock().unwrap().pop_front().unwrap()
    }
}
fn queue(values: Vec<Result<(u16, Value)>>) -> Arc<QueueTransport> {
    Arc::new(QueueTransport {
        responses: std::sync::Mutex::new(
            values
                .into_iter()
                .map(|v| {
                    v.map(|(status, body)| channelkit::http::Response {
                        status,
                        headers: std::collections::BTreeMap::new(),
                        body: body.to_string().into_bytes(),
                    })
                })
                .collect(),
        ),
        paths: std::sync::Mutex::new(vec![]),
        requests: std::sync::Mutex::new(vec![]),
    })
}

#[tokio::test]
async fn media_redirects_validate_every_hop_before_forwarding_credentials() {
    let metadata = json!({"ok":true,"file":{"url_private":"https://files-pri.slack.com/file"}});
    let attachment = Attachment {
        id: "F1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    let transport = queue(vec![
        Ok((200, metadata.clone())),
        Ok((302, json!({}))),
        Ok((200, json!({"synthetic":"content"}))),
    ]);
    transport.responses.lock().unwrap()[1]
        .as_mut()
        .unwrap()
        .headers
        .insert(
            "location".into(),
            "https://files.slack.com/download/file".into(),
        );
    let bytes = adapter()
        .transport(transport.clone())
        .download(&attachment, 1024)
        .await
        .unwrap();
    assert_eq!(
        bytes,
        json!({"synthetic":"content"}).to_string().into_bytes()
    );
    {
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[2].url, "https://files.slack.com/download/file");
        assert_eq!(
            requests[2].headers["authorization"],
            "Bearer synthetic-token"
        );
        assert_eq!(requests[2].max_response_bytes, 1024);
    }
    for destination in [
        "http://files.slack.com/file",
        "https://evil.invalid/file",
        "https://files.slack.com:444/file",
        "https://token@files.slack.com/file",
        "https://files.slack.com/file#fragment",
    ] {
        let transport = queue(vec![Ok((200, metadata.clone())), Ok((302, json!({})))]);
        transport.responses.lock().unwrap()[1]
            .as_mut()
            .unwrap()
            .headers
            .insert("location".into(), destination.into());
        assert!(
            adapter()
                .transport(transport.clone())
                .download(&attachment, 1024)
                .await
                .is_err()
        );
        assert_eq!(transport.requests.lock().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn media_redirect_cycles_are_bounded_and_relative_locations_are_validated() {
    let metadata = json!({"ok":true,"file":{"url_private":"https://files.slack.com/file"}});
    let attachment = Attachment {
        id: "F1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    let transport = queue(vec![
        Ok((200, metadata)),
        Ok((302, json!({}))),
        Ok((302, json!({}))),
        Ok((302, json!({}))),
        Ok((302, json!({}))),
    ]);
    for response in transport.responses.lock().unwrap().iter_mut().skip(1) {
        response
            .as_mut()
            .unwrap()
            .headers
            .insert("Location".into(), "/file".into());
    }
    assert!(matches!(
        adapter()
            .transport(transport.clone())
            .download(&attachment, 1024)
            .await,
        Err(Error::Capacity("Slack media redirects"))
    ));
    assert_eq!(transport.requests.lock().unwrap().len(), 5);
}
#[tokio::test]
async fn external_upload_uses_form_parameters_and_omits_absent_thread() {
    for thread in [None, Some("1000.001".to_owned())] {
        let transport = queue(vec![
            Ok((
                200,
                json!({"ok":true,"file_id":"F1","upload_url":"https://files.slack.com/upload"}),
            )),
            Ok((200, json!({}))),
            Ok((200, json!({"ok":true}))),
        ]);
        let target =
            ConversationKey::new(Provider::Slack, "install", "C1", thread.clone()).unwrap();
        let filename = "résumé + & notes.txt";
        let bytes = b"synthetic\0fixture\n";
        adapter()
            .transport(transport.clone())
            .upload(&target, filename, bytes)
            .await
            .unwrap();
        let requests = transport.requests.lock().unwrap();
        assert_eq!(
            requests[0].headers["content-type"],
            "application/x-www-form-urlencoded"
        );
        let fields: std::collections::BTreeMap<_, _> =
            url::form_urlencoded::parse(&requests[0].body)
                .into_owned()
                .collect();
        assert_eq!(fields["filename"], filename);
        assert_eq!(fields["length"], bytes.len().to_string());
        assert_eq!(requests[1].body, bytes);
        assert!(!requests[1].headers.contains_key("authorization"));
        let completion: Value = serde_json::from_slice(&requests[2].body).unwrap();
        assert_eq!(completion["files"], json!([{"id":"F1","title":filename}]));
        assert_eq!(completion["channel_id"], "C1");
        assert_eq!(
            completion.get("thread_ts"),
            thread.as_ref().map(|s| json!(s)).as_ref()
        );
    }
}
#[tokio::test]
async fn download_uses_get_lookup_with_encoded_file_id() {
    let transport = queue(vec![
        Ok((
            200,
            json!({"ok":true,"file":{"url_private":"https://files-pri.slack.com/file"}}),
        )),
        Ok((200, json!({"synthetic":"content"}))),
    ]);
    let attachment = Attachment {
        id: "F1 +&?".into(),
        name: None,
        media_type: None,
        size: None,
    };
    adapter()
        .transport(transport.clone())
        .download(&attachment, 1024)
        .await
        .unwrap();
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests[0].method, "GET");
    let url = url::Url::parse(&requests[0].url).unwrap();
    assert_eq!(url.path(), "/api/files.info");
    assert_eq!(
        url.query_pairs().collect::<Vec<_>>(),
        vec![("file".into(), attachment.id.into())]
    );
    assert!(requests[0].body.is_empty());
    assert_eq!(requests[1].max_response_bytes, 1024);
    assert_eq!(
        requests[1].headers["authorization"],
        "Bearer synthetic-token"
    );
}

#[tokio::test]
async fn download_accepts_host_budgets_without_allocating_the_budget() {
    // Everruns' default intake budget is 25 MiB. A ceiling is not a request
    // to allocate that many bytes, and must not reject an otherwise small file.
    for budget in [25 * 1024 * 1024, usize::MAX] {
        let transport = queue(vec![
            Ok((
                200,
                json!({"ok":true,"file":{"url_private_download":"https://files.slack.com/download"}}),
            )),
            Ok((200, json!({"small":"file"}))),
        ]);
        let bytes = adapter()
            .transport(transport.clone())
            .download(
                &Attachment {
                    id: "F1".into(),
                    name: None,
                    media_type: None,
                    size: None,
                },
                budget,
            )
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({"small":"file"})
        );
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1].max_response_bytes, 25 * 1024 * 1024);
    }
}

#[tokio::test]
async fn download_prefers_the_native_download_url() {
    for file in [
        json!({"url_private_download":"https://files.slack.com/download"}),
        json!({"url_private_download":"https://files.slack.com/download","url_private":"https://files.slack.com/view"}),
    ] {
        let transport = queue(vec![
            Ok((200, json!({"ok":true,"file":file}))),
            Ok((200, json!({"content":"synthetic"}))),
        ]);
        adapter()
            .transport(transport.clone())
            .download(
                &Attachment {
                    id: "F1".into(),
                    name: None,
                    media_type: None,
                    size: None,
                },
                1024,
            )
            .await
            .unwrap();
        assert_eq!(
            transport.paths.lock().unwrap()[1],
            "https://files.slack.com/download"
        );
    }
}
#[tokio::test]
async fn media_contract_and_agent_surface_operations() {
    let transport = queue(vec![
        Ok((
            200,
            json!({"ok":true,"file_id":"F1","upload_url":"https://files.slack.com/upload"}),
        )),
        Ok((200, json!({}))),
        Ok((200, json!({"ok":true}))),
        Ok((
            200,
            json!({"ok":true,"file":{"url_private":"https://files-pri.slack.com/file"}}),
        )),
        Ok((200, json!({"bytes":"data"}))),
        Ok((200, json!({"ok":true}))),
        Ok((200, json!({"ok":true}))),
    ]);
    let slack = adapter().transport(transport.clone());
    assert_eq!(
        slack.upload(&key(), "hello.txt", b"hello").await.unwrap(),
        "F1"
    );
    let attachment = Attachment {
        id: "F1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    assert!(!slack.download(&attachment, 1024).await.unwrap().is_empty());
    slack.set_status(&key(), "Thinking").await.unwrap();
    slack.set_title(&key(), "Test").await.unwrap();
    assert_eq!(transport.paths.lock().unwrap().len(), 7);
    assert!(slack.upload(&key(), "", b"x").await.is_err());
    assert!(slack.download(&attachment, 0).await.is_err());
    for url in [
        "http://files.slack.com/upload",
        "https://evil.invalid/upload",
        "https://token@files.slack.com/file",
    ] {
        let transport = queue(vec![Ok((
            200,
            json!({"ok":true,"file_id":"F1","upload_url":url}),
        ))]);
        assert!(
            adapter()
                .transport(transport)
                .upload(&key(), "a", b"x")
                .await
                .is_err()
        );
    }
    let transport = queue(vec![
        Ok((
            200,
            json!({"ok":true,"file":{"url_private":"https://files.slack.com/file"}}),
        )),
        Ok((403, json!({}))),
    ]);
    assert!(matches!(
        adapter().transport(transport).download(&attachment, 1024).await,
        Err(Error::Rejected {code}) if code == "media_http_403"
    ));
    let transport = queue(vec![
        Ok((
            200,
            json!({"ok":true,"file_id":"F1","upload_url":"https://files.slack.com/upload"}),
        )),
        Ok((403, json!({}))),
    ]);
    assert!(
        adapter()
            .transport(transport)
            .upload(&key(), "a", b"x")
            .await
            .is_err()
    );
}
#[test]
fn lifecycle_self_filtering_and_bad_configuration() {
    use channelkit_slack::SystemClock;
    assert!(SystemClock.now() > 0);
    assert!(Slack::new("", "T1", "token", "secret").is_err());
    assert!(Slack::from_env("").is_err());
    assert!(
        adapter()
            .api_origin("https://user:pass@example.com/api")
            .is_err()
    );
    assert!(
        adapter()
            .bot_user("U1")
            .receive(&event(
                json!({"type":"message","channel":"C1","ts":"1","user":"U1","text":"self"})
            ))
            .unwrap()
            .events
            .is_empty()
    );
    let edited=adapter().receive(&event(json!({"type":"message","subtype":"message_changed","channel":"C1","message":{"ts":"1","user":"U1","text":"changed"}}))).unwrap();
    assert!(matches!(edited.events[0].kind, EventKind::Updated(_)));
    let deleted=adapter().receive(&event(json!({"type":"message","subtype":"message_deleted","channel":"C1","deleted_ts":"1","previous_message":{"thread_ts":"1"}}))).unwrap();
    assert!(matches!(deleted.events[0].kind, EventKind::Deleted(_)));
    assert!(
        adapter()
            .receive(&request(json!({"type":"other","team_id":"T1"})))
            .unwrap()
            .events
            .is_empty()
    );
}
#[tokio::test]
async fn transport_failure_and_api_error_code_sanitization() {
    let slack = adapter().transport(queue(vec![Err(Error::Transport)]));
    assert!(matches!(
        slack.post(&key(), Content::from("x")).await,
        Err(Error::DeliveryUnknown)
    ));
    let slack = adapter().transport(queue(vec![Err(Error::Transport)]));
    assert!(matches!(
        slack.lookup_user("U1").await,
        Err(Error::Transport)
    ));
    let slack = adapter().transport(queue(vec![Ok((
        200,
        json!({"ok":false,"error":"ratelimited"}),
    ))]));
    assert!(matches!(
        slack.lookup_user("U1").await,
        Err(Error::RateLimited { .. })
    ));
    let slack = adapter().transport(queue(vec![Ok((
        200,
        json!({"ok":false,"error":"sensitive text with spaces"}),
    ))]));
    assert!(
        matches!(slack.lookup_user("U1").await,Err(Error::Rejected{code})if code=="provider_error")
    );
    assert!(
        adapter()
            .api_call("../secrets", json!({}), false)
            .await
            .is_err()
    );
    let slack = adapter().transport(queue(vec![Ok((200, json!({"ok":true,"ts":"1"})))]));
    let stream = Box::pin(futures_util::stream::iter([Ok("hello".into())]));
    slack
        .stream(&key(), stream, CancellationToken::new())
        .await
        .unwrap();
    assert!(
        adapter()
            .react(
                &MessageRef {
                    conversation: key(),
                    id: "1".into()
                },
                None
            )
            .await
            .is_err()
    );
    assert!(
        adapter()
            .react(
                &MessageRef {
                    conversation: key(),
                    id: "1".into()
                },
                Some("")
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn native_history_keeps_self_and_bot_authorship_and_edit_delete() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"messages":[{"user":"SELF","bot_id":"B1","ts":"1","text":"ours"},{"bot_id":"B2","ts":"2","text":"another bot"},{"user":"U1","ts":"3","text":"human"}]})),
        (200, json!({"ok":true})), (200, json!({"ok":true}))
    ]).await;
    let slack = adapter()
        .bot_user("SELF")
        .api_origin(&server.origin)
        .unwrap();
    assert_eq!(slack.capabilities().history, Support::Native);
    let channels = Channels::builder().adapter(slack.clone()).build().unwrap();
    let history = channels
        .thread(key())
        .unwrap()
        .history(None, 10)
        .await
        .unwrap();
    assert_eq!(history.messages.len(), 3);
    assert!(history.messages[0].author.is_bot);
    assert!(history.messages[1].author.is_bot);
    assert!(!history.messages[2].author.is_bot);
    slack
        .edit(&history.messages[0].reference, Content::from("edited"))
        .await
        .unwrap();
    slack.delete(&history.messages[0].reference).await.unwrap();
}

#[tokio::test]
async fn accepted_but_missing_receipts_preserve_partial_outcomes() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"first"})),
        (200, json!({"ok":true})),
    ])
    .await;
    match adapter()
        .api_origin(&server.origin)
        .unwrap()
        .post(&key(), Content::from("x".repeat(4001)))
        .await
    {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "first");
            assert!(matches!(*source, Error::DeliveryUnknown));
        }
        _ => panic!("earlier acceptance cannot disappear"),
    }
}

#[tokio::test]
async fn typing_requires_assistant_thread_context() {
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    slack
        .typing(&MessageRef {
            conversation: key(),
            id: "1".into(),
        })
        .await
        .unwrap();
    let unthreaded = ConversationKey::new(Provider::Slack, "install", "D1", None).unwrap();
    assert!(matches!(
        slack
            .typing(&MessageRef {
                conversation: unthreaded,
                id: "1".into()
            })
            .await,
        Err(Error::Unsupported(_))
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn malformed_success_is_ambiguous_and_malformed_history_is_rejected() {
    let server = Server::start_raw(vec![(200, b"not JSON".to_vec())]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    assert!(matches!(
        slack.post(&key(), Content::from("test")).await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    let server = Server::start(vec![(200, json!({"ok":true,"messages":["bad",false]}))]).await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .history(&key(), None, 10)
            .await,
        Err(Error::InvalidResponse)
    ));
    assert!(Slack::new("x".repeat(257), "T1", "test", "test").is_err());
    let slack = adapter();
    for value in [json!("bad"), json!(false), json!([])] {
        assert!(slack.receive(&event(json!({"type":"message","subtype":"message_changed","channel":"C1","message":value}))).is_err());
    }
}

#[tokio::test]
async fn control_actors_and_stream_chunk_limits_are_preserved() {
    let request =
        event(json!({"type":"agent_session_stopped","channel":"D1","thread_ts":"1","user":"U1"}));
    let ingress = adapter().receive(&request).unwrap();
    assert!(
        matches!(&ingress.events[0].kind, EventKind::Control { actor: Some(user), action: Control::Stop, .. } if user.id == "U1")
    );
    assert!(
        adapter()
            .receive(&event(
                json!({"type":"agent_session_stopped","channel":"D1","thread_ts":"1"})
            ))
            .is_err()
    );
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"stream"})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
    ])
    .await;
    let target = ConversationKey::new(Provider::Slack, "install", "D1", Some("1".into())).unwrap();
    let source = Box::pin(futures_util::stream::iter([
        Ok(String::new()),
        Ok("🙂".repeat(12001)),
    ]));
    adapter()
        .api_origin(&server.origin)
        .unwrap()
        .stream(&target, source, CancellationToken::new())
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    let first: Value = serde_json::from_slice(&requests[1].body).unwrap();
    let second: Value = serde_json::from_slice(&requests[2].body).unwrap();
    assert_eq!(
        first["markdown_text"].as_str().unwrap().chars().count(),
        12000
    );
    assert_eq!(second["markdown_text"].as_str().unwrap(), "🙂");
}

#[tokio::test]
async fn post_edit_streaming_throttles_updates_and_reports_visible_partial_output() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"first"})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let source = Box::pin(futures_util::stream::iter([
        Ok("hello".into()),
        Ok(" ".into()),
        Ok("world".into()),
    ]));
    let receipt = slack
        .stream(&key(), source, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "first");
    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/chat.postMessage");
    assert_eq!(requests[1].path, "/chat.update");
    let update: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(update["blocks"][0]["text"], "hello world");
    let server = Server::start(vec![(200, json!({"ok":true,"ts":"first"}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let source = Box::pin(futures_util::stream::iter([
        Ok("hello".into()),
        Err(Error::Cancelled),
    ]));
    match slack.stream(&key(), source, CancellationToken::new()).await {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "first");
            assert!(matches!(*source, Error::Cancelled));
        }
        _ => panic!("visible reply cannot lose its receipt"),
    }
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    let server = Server::start(vec![(200, json!({"ok":false,"error":"internal_error"}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let source = Box::pin(futures_util::stream::iter([Ok("hello".into())]));
    assert!(matches!(
        slack.stream(&key(), source, CancellationToken::new()).await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    let source = Box::pin(futures_util::stream::iter([Ok(String::new())]));
    assert!(matches!(
        slack.stream(&key(), source, CancellationToken::new()).await,
        Err(Error::InvalidInput("empty stream"))
    ));
}
#[tokio::test]
async fn definitive_native_rejection_can_fallback_but_unknown_acceptance_cannot() {
    let target = ConversationKey::new(Provider::Slack, "install", "D1", Some("1".into())).unwrap();
    let server = Server::start(vec![
        (
            200,
            json!({"ok":false,"error":"channel_type_not_supported"}),
        ),
        (200, json!({"ok":true,"ts":"fallback"})),
    ])
    .await;
    let receipt = adapter()
        .api_origin(&server.origin)
        .unwrap()
        .stream(
            &target,
            Box::pin(futures_util::stream::iter([Ok("hello".into())])),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "fallback");
    assert_eq!(server.requests.lock().unwrap()[1].path, "/chat.postMessage");
    let server = Server::start(vec![(503, json!({}))]).await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .stream(
                &target,
                Box::pin(futures_util::stream::iter([Ok("hello".into())])),
                CancellationToken::new()
            )
            .await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn stalled_native_and_post_edit_sources_return_deadline_and_confirmed_receipts() {
    use futures_util::StreamExt;
    let native = adapter().transport(queue(vec![
        Ok((200, json!({"ok":true,"ts":"stream"}))),
        Ok((200, json!({"ok":true}))),
    ]));
    let target = ConversationKey::new(Provider::Slack, "install", "D1", Some("1".into())).unwrap();
    match native
        .stream(
            &target,
            Box::pin(futures_util::stream::pending()),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "stream");
            assert!(matches!(*source, Error::DeadlineExceeded));
        }
        _ => panic!("native deadline must stop and preserve the started stream"),
    }
    let slack = adapter().transport(queue(vec![Ok((200, json!({"ok":true,"ts":"first"})))]));
    let source =
        futures_util::stream::iter([Ok("hello".into())]).chain(futures_util::stream::pending());
    match slack
        .stream(&key(), Box::pin(source), CancellationToken::new())
        .await
    {
        Err(Error::PartialDelivery { confirmed, source }) => {
            assert_eq!(confirmed[0].id, "first");
            assert!(matches!(*source, Error::DeadlineExceeded));
        }
        _ => panic!("post/edit deadline must preserve visible output"),
    }
}

#[tokio::test]
async fn history_omits_absent_arguments_and_preserves_explicit_thread_and_cursor() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"messages":[]})),
        (200, json!({"ok":true,"messages":[]})),
    ])
    .await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let mut root = key();
    root.thread = None;
    slack.history(&root, None, 5).await.unwrap();
    slack.history(&key(), Some("page-2"), 10).await.unwrap();
    let requests = server.requests.lock().unwrap();
    let first: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert!(requests[0].path.ends_with("conversations.history"));
    assert_eq!(first, json!({"channel":"C1","limit":5}));
    assert!(requests[1].headers.starts_with("GET "));
    assert!(requests[1].body.is_empty());
    let url = url::Url::parse(&format!("http://fixture{}", requests[1].path)).unwrap();
    assert_eq!(url.path(), "/conversations.replies");
    let query = url
        .query_pairs()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(query["channel"], "C1");
    assert_eq!(query["limit"], "10");
    assert_eq!(query["cursor"], "page-2");
    assert_eq!(query["ts"], "1000.001");
}

#[tokio::test]
async fn upload_options_preserve_native_or_markdown_comments_and_return_the_file_receipt() {
    use channelkit_slack::SlackUploadOptions;
    for markdown in [false, true] {
        let transport = queue(vec![
            Ok((
                200,
                json!({"ok":true,"file_id":"F1","upload_url":"https://files.slack.com/upload"}),
            )),
            Ok((200, json!({}))),
            Ok((
                200,
                json!({"ok":true,"files":[{"id":"F1","permalink":"https://workspace.slack.com/files/F1"}]}),
            )),
        ]);
        let options = if markdown {
            SlackUploadOptions {
                markdown_comment: Some("**Synthetic comment**".into()),
                ..Default::default()
            }
        } else {
            SlackUploadOptions {
                initial_comment: Some("Synthetic comment".into()),
                ..Default::default()
            }
        };
        let file = adapter()
            .transport(transport.clone())
            .upload_with_options(&key(), "notes.txt", b"synthetic", &options)
            .await
            .unwrap();
        assert_eq!(file.id, "F1");
        assert_eq!(
            file.permalink.as_deref(),
            Some("https://workspace.slack.com/files/F1")
        );
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 3);
        let completion: Value = serde_json::from_slice(&requests[2].body).unwrap();
        if markdown {
            assert_eq!(
                completion["blocks"],
                json!([{"type":"markdown","text":"**Synthetic comment**"}])
            );
            assert!(completion.get("initial_comment").is_none());
        } else {
            assert_eq!(completion["initial_comment"], "Synthetic comment");
            assert!(completion.get("blocks").is_none());
        }
    }
    let transport = queue(vec![]);
    let slack = adapter().transport(transport.clone());
    for options in [
        SlackUploadOptions {
            initial_comment: Some("one".into()),
            markdown_comment: Some("two".into()),
        },
        SlackUploadOptions {
            markdown_comment: Some("x".repeat(12001)),
            ..Default::default()
        },
        SlackUploadOptions {
            initial_comment: Some("x".repeat(40001)),
            ..Default::default()
        },
    ] {
        assert!(
            slack
                .upload_with_options(&key(), "notes.txt", b"synthetic", &options)
                .await
                .is_err()
        );
    }
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn ingress_only_verifies_before_oauth_and_cannot_transmit_a_placeholder_token() {
    let transport = queue(vec![]);
    let slack = Slack::new_ingress("install", "T1", "synthetic-secret")
        .unwrap()
        .clock(Arc::new(FixedClock))
        .transport(transport.clone());
    let signed = request(json!({"type":"url_verification","challenge":"test-challenge"}));
    channelkit_slack::verify_signature("synthetic-secret", &signed, 1000).unwrap();
    assert_eq!(
        slack.receive(&signed).unwrap().response.body,
        json!({"challenge":"test-challenge"}).to_string().as_bytes()
    );
    assert!(matches!(
        slack.capabilities().streaming,
        Support::Unsupported
    ));
    assert!(matches!(
        slack.api_call("auth.test", json!({}), false).await,
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        slack.post(&key(), Content::Text("synthetic".into())).await,
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        slack.upload(&key(), "notes.txt", b"synthetic").await,
        Err(Error::Unsupported(_))
    ));
    assert!(
        slack
            .receive(&event(
                json!({"type":"message","channel":"C1","user":"U1","ts":"1.0","text":"hello"})
            ))
            .is_ok()
    );
    let wrong = request(
        json!({"type":"event_callback","team_id":"T2","event_id":"E1","event":{"type":"message","channel":"C1","user":"U1","ts":"1.0","text":"hello"}}),
    );
    assert!(matches!(slack.receive(&wrong), Err(Error::Scope)));
    assert!(channelkit_slack::verify_signature("", &signed, 1000).is_err());
    assert!(channelkit_slack::verify_signature("wrong-secret", &signed, 1000).is_err());
    assert!(channelkit_slack::verify_signature("synthetic-secret", &signed, 1301).is_err());
    assert!(Slack::new_ingress("install", "T1", "").is_err());
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn native_history_retains_host_policy_context_without_private_urls() {
    let server = Server::start(vec![(200, json!({"ok":true,"messages":[
        {"ts":"1.0","user":"U1","text":"joined","subtype":"channel_join"},
        {"ts":"2.0","user":"U2","text":"file","subtype":"file_share","files":[{"id":"F1","name":"one.png","url_private":"https://files.slack.com/private-secret"}]},
        {"ts":"3.0","user":"U3","text":"reply","subtype":"thread_broadcast"}
    ],"response_metadata":{"next_cursor":"next"}}))]).await;
    let slack = adapter().api_origin(&server.origin).unwrap();
    let history = slack.history_with_context(&key(), None, 100).await.unwrap();
    assert_eq!(history.messages.len(), 3);
    assert_eq!(history.next_cursor.as_deref(), Some("next"));
    assert!(!history.complete);
    assert_eq!(
        history.messages[0].context.subtype.as_deref(),
        Some("channel_join")
    );
    assert_eq!(
        history.messages[1].context.subtype.as_deref(),
        Some("file_share")
    );
    assert_eq!(
        history.messages[2].context.subtype.as_deref(),
        Some("thread_broadcast")
    );
    assert_eq!(history.messages[1].message.author.id, "U2");
    assert_eq!(
        history.messages[1].context.files[0].id.as_deref(),
        Some("F1")
    );
    assert!(
        !serde_json::to_string(&history.messages[1].context)
            .unwrap()
            .contains("private-secret")
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn actorless_system_history_does_not_discard_a_page_of_real_messages() {
    let server = Server::start(vec![(
        200,
        json!({"ok":true,"messages":[
            {"ts":"1.0","text":"Message removed","subtype":"tombstone"},
            {"ts":"2.0","user":"U1","text":"actual message"}
        ]}),
    )])
    .await;
    let history = adapter()
        .api_origin(&server.origin)
        .unwrap()
        .history_with_context(&key(), None, 100)
        .await
        .unwrap();
    assert_eq!(history.messages.len(), 1);
    assert_eq!(history.messages[0].message.author.id, "U1");
    assert_eq!(history.messages[0].message.text, "actual message");
}

#[test]
fn multi_select_preserves_the_selected_ids() {
    let value = json!({"type":"block_actions","team":{"id":"T1"},"user":{"id":"U1"},"channel":{"id":"C1"},"message":{"ts":"1"},
 "actions":[{"action_id":"pick","action_ts":"2","selected_options":[{"value":"one"},{"value":"two"}]}]});
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("payload", &value.to_string())
        .finish();
    let ingress = adapter()
        .receive(
            &sign(form.into_bytes(), "1000")
                .header("content-type", "application/x-www-form-urlencoded"),
        )
        .unwrap();
    let EventKind::Action(action) = &ingress.events[0].kind else {
        panic!()
    };
    let ui = Ui::builder()
        .select(
            "pick",
            "Pick",
            [Button::new("one", "One"), Button::new("two", "Two")],
            true,
        )
        .build()
        .unwrap();
    assert!(
        matches!(ui.submission(action),Ok(UiSubmission::Choice{values,..}) if values==["one","two"])
    );
}
