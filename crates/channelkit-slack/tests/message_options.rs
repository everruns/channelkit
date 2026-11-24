use channelkit::{Content, ConversationKey, Error, MessageRef, Provider};
use channelkit_slack::{
    Clock, Slack, SlackButton, SlackCard, SlackMessageMetadata, SlackPostOptions,
};
use channelkit_test_support::Server;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

fn slack() -> Slack {
    Slack::new("install", "T1", "synthetic-token", "synthetic-secret").unwrap()
}
fn target() -> ConversationKey {
    ConversationKey::new(Provider::Slack, "install", "C1", Some("1".into())).unwrap()
}
fn card() -> SlackCard {
    SlackCard {
        title: Some("Approval".into()),
        text: "Allow the requested operation?".into(),
        actions: vec![
            SlackButton {
                action_id: "approve".into(),
                label: "Approve".into(),
                value: Some("host-binding".into()),
                url: None,
            },
            SlackButton {
                action_id: "view".into(),
                label: "Open view".into(),
                value: None,
                url: Some("https://example.com/session".into()),
            },
        ],
    }
}
fn options() -> SlackPostOptions {
    SlackPostOptions {
        metadata: Some(SlackMessageMetadata {
            event_type: "host_reply".into(),
            event_payload: BTreeMap::from([("correlation".into(), json!("input-1"))]),
        }),
    }
}

#[tokio::test]
async fn options_preserve_metadata_on_every_split_part() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2"})),
        (200, json!({"ok":true,"ts":"3"})),
    ])
    .await;
    let receipt = slack()
        .api_origin(&server.origin)
        .unwrap()
        .post_with_options(&target(), Content::Text("a".repeat(4001)), &options())
        .await
        .unwrap();
    assert_eq!(receipt.messages.len(), 2);
    let requests = server.requests.lock().unwrap();
    for request in requests.iter() {
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(
            payload["metadata"],
            json!({"event_type":"host_reply","event_payload":{"correlation":"input-1"}})
        );
        assert_eq!(payload["unfurl_links"], false);
        assert_eq!(payload["thread_ts"], "1");
    }
}

#[tokio::test]
async fn markdown_fallback_preserves_full_text_and_metadata_but_never_discards_card_actions() {
    let server = Server::start(vec![
        (200, json!({"ok":false,"error":"invalid_blocks"})),
        (200, json!({"ok":true,"ts":"2"})),
        (200, json!({"ok":false,"error":"invalid_blocks"})),
    ])
    .await;
    let slack = slack().api_origin(&server.origin).unwrap();
    let text = "a".repeat(4500);
    let receipt = slack
        .post_with_options(&target(), Content::Markdown(text.clone()), &options())
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "2");
    assert!(matches!(
        slack.post_card(&target(), &card(), &options()).await,
        Err(Error::Rejected { .. })
    ));
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    let fallback: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(fallback["text"], text);
    assert_eq!(
        fallback["metadata"]["event_payload"]["correlation"],
        "input-1"
    );
    assert!(fallback.get("blocks").is_none());
    assert_eq!(fallback["mrkdwn"], false);
}

#[tokio::test]
async fn native_cards_preserve_independent_action_values_links_and_private_destination() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2"})),
        (200, json!({"ok":true,"message_ts":"3"})),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = slack().api_origin(&server.origin).unwrap();
    let receipt = slack
        .post_card(&target(), &card(), &options())
        .await
        .unwrap();
    assert_eq!(
        slack
            .post_ephemeral(&target(), "U1", &card())
            .await
            .unwrap(),
        "3"
    );
    slack
        .edit_card(&receipt.messages[0], &card())
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests[1].path, "/chat.postEphemeral");
    assert_eq!(requests[2].path, "/chat.update");
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["blocks"][2]["elements"][0]["value"], "host-binding");
    assert_eq!(
        body["blocks"][2]["elements"][1]["url"],
        "https://example.com/session"
    );
    assert!(body["blocks"][2]["elements"][1].get("value").is_none());
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[1].body).unwrap()["user"],
        "U1"
    );
}

#[tokio::test]
async fn invalid_cards_metadata_and_scope_fail_before_http() {
    let server = Server::start(vec![]).await;
    let slack = slack().api_origin(&server.origin).unwrap();
    let mut wrong = target();
    wrong.installation = "other".into();
    assert!(matches!(
        slack.post_card(&wrong, &card(), &options()).await,
        Err(Error::Scope)
    ));
    assert!(matches!(
        slack.post_ephemeral(&wrong, "U1", &card()).await,
        Err(Error::Scope)
    ));
    assert!(slack.post_ephemeral(&target(), "", &card()).await.is_err());
    assert!(
        slack
            .edit_card(
                &MessageRef {
                    conversation: target(),
                    id: String::new()
                },
                &card()
            )
            .await
            .is_err()
    );
    for field in [
        "title",
        "body",
        "id",
        "label",
        "value",
        "url",
        "count",
        "duplicate",
    ] {
        let mut card = card();
        match field {
            "title" => card.title = Some("a".repeat(151)),
            "body" => card.text = "a".repeat(3001),
            "id" => card.actions[0].action_id = String::new(),
            "label" => card.actions[0].label = "a".repeat(76),
            "value" => card.actions[0].value = Some("a".repeat(2001)),
            "url" => card.actions[0].url = Some("http://evil.invalid/link".into()),
            "count" => card.actions = vec![card.actions[0].clone(); 6],
            _ => card.actions[1].action_id = card.actions[0].action_id.clone(),
        }
        assert!(
            slack
                .post_card(&target(), &card, &SlackPostOptions::default())
                .await
                .is_err(),
            "{field}"
        );
    }
    for metadata in [
        SlackMessageMetadata {
            event_type: String::new(),
            event_payload: BTreeMap::new(),
        },
        SlackMessageMetadata {
            event_type: "event".into(),
            event_payload: BTreeMap::from([("value".into(), json!("x".repeat(4000)))]),
        },
    ] {
        assert!(
            slack
                .post_with_options(
                    &target(),
                    Content::from("hello"),
                    &SlackPostOptions {
                        metadata: Some(metadata)
                    }
                )
                .await
                .is_err()
        );
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

struct Capture {
    requests: Mutex<Vec<channelkit::http::Request>>,
    status: u16,
}
#[channelkit::async_trait]
impl channelkit::http::Transport for Capture {
    async fn execute(
        &self,
        request: channelkit::http::Request,
    ) -> channelkit::Result<channelkit::http::Response> {
        self.requests.lock().unwrap().push(request);
        Ok(channelkit::http::Response {
            status: self.status,
            headers: BTreeMap::new(),
            body: b"ok".to_vec(),
        })
    }
}
struct FixedClock(u64);
impl Clock for FixedClock {
    fn now(&self) -> u64 {
        self.0
    }
}
fn socket_response(slack: &Slack, url: &str) -> channelkit_slack::SlackResponseUrl {
    slack.receive_socket_mode(json!({"type":"interactive","envelope_id":"E1","payload":{"type":"block_actions","team":{"id":"T1"},"user":{"id":"U1"},"channel":{"id":"C1"},"container":{"message_ts":"2","is_ephemeral":true},"response_url":url,"actions":[]}}).to_string().as_bytes()).unwrap().interaction_response.unwrap()
}

#[tokio::test]
async fn ephemeral_replacement_is_scoped_expiring_redacted_and_never_uses_bot_auth() {
    let transport = Arc::new(Capture {
        requests: Mutex::new(vec![]),
        status: 200,
    });
    let slack = slack()
        .clock(Arc::new(FixedClock(1000)))
        .transport(transport.clone());
    let response = socket_response(&slack, "https://hooks.slack.com/actions/T1/123/secret");
    assert!(!format!("{response:?}").contains("secret"));
    let saved = serde_json::to_string(&response).unwrap();
    let restored = serde_json::from_str(&saved).unwrap();
    slack.replace_ephemeral(&restored, &card()).await.unwrap();
    {
        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(!requests[0].headers.contains_key("authorization"));
        assert_eq!(
            serde_json::from_slice::<Value>(&requests[0].body).unwrap()["replace_original"],
            true
        );
    }
    let expired = slack.clone().clock(Arc::new(FixedClock(2800)));
    assert!(matches!(
        expired.replace_ephemeral(&response, &card()).await,
        Err(Error::ReplyWindowClosed)
    ));
    let different = Slack::new("other", "T1", "token", "secret").unwrap();
    assert!(matches!(
        different.replace_ephemeral(&response, &card()).await,
        Err(Error::Scope)
    ));
    let reinstalled = Slack::new("install", "T2", "token", "secret").unwrap();
    assert!(matches!(
        reinstalled.replace_ephemeral(&response, &card()).await,
        Err(Error::Scope)
    ));
    let forged = saved.replace("hooks.slack.com", "evil.invalid");
    assert!(
        slack
            .replace_ephemeral(&serde_json::from_str(&forged).unwrap(), &card())
            .await
            .is_err()
    );
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn agent_methods_use_current_api_and_fallback_only_after_definite_unknown_method() {
    let server = Server::start(vec![
        (200, json!({"ok":true})),
        (200, json!({"ok":false,"error":"unknown_method"})),
        (200, json!({"ok":true})),
        (503, json!({})),
    ])
    .await;
    let slack = slack().api_origin(&server.origin).unwrap();
    slack.set_status(&target(), "Thinking").await.unwrap();
    slack.set_title(&target(), "Title").await.unwrap();
    assert!(matches!(
        slack.set_status(&target(), "Thinking").await,
        Err(Error::DeliveryUnknown)
    ));
    let mut no_thread = target();
    no_thread.thread = None;
    assert!(slack.set_status(&no_thread, "").await.is_err());
    assert!(slack.set_title(&target(), &"x".repeat(251)).await.is_err());
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
        [
            "/agents.sessions.setStatus",
            "/agents.sessions.rename",
            "/assistant.threads.setTitle",
            "/agents.sessions.setStatus",
        ]
    );
}

#[tokio::test]
async fn ambiguous_card_and_private_sends_are_not_retried() {
    let server = Server::start(vec![(503, json!({})), (200, json!({"ok":true}))]).await;
    let slack = slack().api_origin(&server.origin).unwrap();
    assert!(matches!(
        slack
            .post_card(&target(), &card(), &SlackPostOptions::default())
            .await,
        Err(Error::DeliveryUnknown)
    ));
    assert!(matches!(
        slack.post_ephemeral(&target(), "U1", &card()).await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    for status in [429, 503, 403] {
        let transport = Arc::new(Capture {
            requests: Mutex::new(vec![]),
            status,
        });
        let slack = slack.clone().transport(transport.clone());
        let response = socket_response(&slack, "https://hooks.slack.com/actions/T1/123/secret");
        let result = slack.replace_ephemeral(&response, &card()).await;
        match status {
            429 => assert!(matches!(result, Err(Error::RateLimited { .. }))),
            503 => assert!(matches!(result, Err(Error::DeliveryUnknown))),
            _ => assert!(matches!(result, Err(Error::Rejected { .. }))),
        }
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn single_message_post_retains_identity_and_never_splits_its_fallback() {
    let server = Server::start(vec![
        (200, json!({"ok":false,"error":"invalid_blocks"})),
        (200, json!({"ok":true,"ts":"1.2"})),
    ])
    .await;
    let adapter = slack().api_origin(&server.origin).unwrap();
    let receipt = adapter
        .post_markdown_single(&target(), "**hello**", &options(), Some("host-call-1"))
        .await
        .unwrap();
    assert_eq!(receipt.messages.len(), 1);
    {
        let requests = server.requests.lock().unwrap();
        for request in requests.iter() {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(body["client_msg_id"], "host-call-1");
            assert_eq!(body["metadata"]["event_payload"]["correlation"], "input-1");
        }
        assert_eq!(requests.len(), 2);
    }

    let server = Server::start(vec![(200, json!({"ok":false,"error":"invalid_blocks"}))]).await;
    let adapter = slack().api_origin(&server.origin).unwrap();
    assert!(
        matches!(adapter.post_markdown_single(&target(), &"x".repeat(40_001), &options(), None).await,
        Err(Error::Rejected { code }) if code == "invalid_blocks")
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    for invalid in ["", "x/secret", &"x".repeat(129)] {
        assert!(
            adapter
                .post_markdown_single(&target(), "hello", &options(), Some(invalid))
                .await
                .is_err()
        );
    }
    assert!(
        adapter
            .post_markdown_single(&target(), &"x".repeat(600_001), &options(), None)
            .await
            .is_err()
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}
