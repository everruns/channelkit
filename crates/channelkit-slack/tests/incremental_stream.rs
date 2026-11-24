use channelkit::{
    Adapter, Content, ConversationKey, Error, MAX_OUTPUT_BYTES, MessageRef, Provider,
};
use channelkit_slack::{Slack, StreamRecipient};
use channelkit_test_support::Server;
use serde_json::{Value, json};

fn adapter(server: &Server) -> Slack {
    Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
        .unwrap()
        .api_origin(&server.origin)
        .unwrap()
}

fn target() -> ConversationKey {
    ConversationKey::new(Provider::Slack, "install", "D1", Some("1000.001".into())).unwrap()
}

fn handle() -> MessageRef {
    MessageRef {
        conversation: target(),
        id: "1000.002".into(),
    }
}

#[tokio::test]
async fn recovered_known_handle_closure_accepts_already_closed_but_preserves_permissions() {
    for (code, settled) in [
        ("message_not_in_streaming_state", true),
        ("message_not_found", true),
        ("missing_scope", false),
    ] {
        let server = Server::start(vec![(200, json!({"ok":false,"error":code}))]).await;
        assert_eq!(
            adapter(&server).stop_stream(&handle()).await.is_ok(),
            settled
        );
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn host_can_checkpoint_resume_and_retract_the_same_stream() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"1000.002"})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = adapter(&server);
    let opened = slack
        .start_stream(
            &target(),
            Some(&StreamRecipient {
                user_id: "U1".into(),
                team_id: Some("T1".into()),
            }),
        )
        .await
        .unwrap();
    let checkpoint = serde_json::to_vec(&opened).unwrap();
    let resumed: MessageRef = serde_json::from_slice(&checkpoint).unwrap();
    assert_eq!(resumed, handle());
    slack.append_stream(&resumed, "original").await.unwrap();
    slack.stop_stream(&resumed).await.unwrap();
    slack
        .edit(&resumed, Content::Markdown("replacement".into()))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
        [
            "/chat.startStream",
            "/chat.appendStream",
            "/chat.stopStream",
            "/chat.update",
        ]
    );
    let bodies: Vec<Value> = requests
        .iter()
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(
        bodies[0],
        json!({"channel":"D1","thread_ts":"1000.001","recipient_user_id":"U1","recipient_team_id":"T1"})
    );
    assert_eq!(
        bodies[1],
        json!({"channel":"D1","ts":"1000.002","markdown_text":"original"})
    );
    assert_eq!(bodies[2], json!({"channel":"D1","ts":"1000.002"}));
    assert_eq!(bodies[3]["ts"], "1000.002");
}

#[tokio::test]
async fn absent_recipient_fields_are_omitted() {
    let server = Server::start(vec![(200, json!({"ok":true,"ts":"1"})); 2]).await;
    let slack = adapter(&server);
    slack.start_stream(&target(), None).await.unwrap();
    slack
        .start_stream(
            &target(),
            Some(&StreamRecipient {
                user_id: "U1".into(),
                team_id: None,
            }),
        )
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    let first: Value = serde_json::from_slice(&requests[0].body).unwrap();
    let second: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert!(first.get("recipient_user_id").is_none());
    assert!(first.get("recipient_team_id").is_none());
    assert_eq!(second["recipient_user_id"], "U1");
    assert!(second.get("recipient_team_id").is_none());
}

#[tokio::test]
async fn invalid_scope_targets_handles_and_recipients_never_send() {
    let server = Server::start(vec![]).await;
    let slack = adapter(&server);
    for field in ["provider", "installation", "thread", "channel"] {
        let mut target = target();
        match field {
            "provider" => target.provider = Provider::Discord,
            "installation" => target.installation = "other".into(),
            "thread" => target.thread = None,
            _ => target.channel = "C1".into(),
        }
        assert!(slack.start_stream(&target, None).await.is_err());
        let reference = MessageRef {
            conversation: target,
            id: "1".into(),
        };
        assert!(slack.append_stream(&reference, "text").await.is_err());
        assert!(slack.stop_stream(&reference).await.is_err());
    }
    for id in [String::new(), "x".repeat(257)] {
        let reference = MessageRef { id, ..handle() };
        assert!(slack.append_stream(&reference, "text").await.is_err());
        assert!(slack.stop_stream(&reference).await.is_err());
    }
    for recipient in [
        StreamRecipient {
            user_id: String::new(),
            team_id: None,
        },
        StreamRecipient {
            user_id: "x".repeat(257),
            team_id: None,
        },
        StreamRecipient {
            user_id: "U1".into(),
            team_id: Some(String::new()),
        },
        StreamRecipient {
            user_id: "U1".into(),
            team_id: Some("x".repeat(257)),
        },
    ] {
        assert!(
            slack
                .start_stream(&target(), Some(&recipient))
                .await
                .is_err()
        );
    }
    assert!(
        slack
            .append_stream(&handle(), &"x".repeat(MAX_OUTPUT_BYTES + 1))
            .await
            .is_err()
    );
    slack.append_stream(&handle(), "").await.unwrap();
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn unicode_appends_split_without_truncation() {
    let server = Server::start(vec![(200, json!({"ok":true})); 2]).await;
    let text = "🦀".repeat(12001);
    adapter(&server)
        .append_stream(&handle(), &text)
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    let parts: Vec<String> = requests
        .iter()
        .map(|r| {
            serde_json::from_slice::<Value>(&r.body).unwrap()["markdown_text"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert!(parts.iter().all(|part| part.chars().count() <= 12000));
    assert_eq!(parts.concat(), text);
}

#[tokio::test]
async fn ambiguous_start_and_stop_are_never_retried() {
    for body in [
        json!({"ok":true}),
        json!({"ok":true,"ts":""}),
        json!({"ok":true,"ts":"x".repeat(257)}),
    ] {
        let server = Server::start(vec![(200, body)]).await;
        assert!(matches!(
            adapter(&server).start_stream(&target(), None).await,
            Err(Error::DeliveryUnknown)
        ));
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
    let server = Server::start(vec![(503, json!({}))]).await;
    assert!(matches!(
        adapter(&server).start_stream(&target(), None).await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    let server = Server::start(vec![(503, json!({}))]).await;
    assert!(matches!(
        adapter(&server).stop_stream(&handle()).await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn failed_append_preserves_the_open_reference_and_failure_kind() {
    for (status, body) in [
        (503, json!({})),
        (429, json!({})),
        (200, json!({"ok":false,"error":"missing_scope"})),
    ] {
        let server = Server::start(vec![(200, json!({"ok":true})), (status, body)]).await;
        let result = adapter(&server)
            .append_stream(&handle(), &"a".repeat(12001))
            .await;
        match result {
            Err(Error::PartialDelivery { confirmed, source }) => {
                assert_eq!(confirmed, vec![handle()]);
                match status {
                    503 => assert!(matches!(*source, Error::DeliveryUnknown)),
                    429 => assert!(matches!(*source, Error::RateLimited { .. })),
                    _ => assert!(matches!(*source, Error::Rejected { .. })),
                }
            }
            _ => panic!("open stream and cause must survive append failure"),
        }
        assert_eq!(server.requests.lock().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn first_append_refusal_preserves_retry_advice_without_claiming_an_accepted_prefix() {
    for (status, body) in [
        (429, json!({})),
        (200, json!({"ok":false,"error":"missing_scope"})),
    ] {
        let server = Server::start(vec![(status, body)]).await;
        let error = adapter(&server)
            .append_stream(&handle(), "no accepted prefix")
            .await
            .unwrap_err();
        if status == 429 {
            assert!(matches!(error, Error::RateLimited { .. }));
        } else {
            assert!(matches!(error, Error::Rejected { code } if code == "missing_scope"));
        }
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
}
