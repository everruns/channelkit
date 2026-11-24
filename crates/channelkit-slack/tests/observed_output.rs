use channelkit::{
    Content, ConversationKey, Error, MessageRef, Provider, ReceiptObserver, Result, async_trait,
};
use channelkit_slack::{
    MAX_MARKDOWN_CHARS, Slack, SlackMessageMetadata, SlackPostOptions, markdown_payloads,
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
    ConversationKey::new(Provider::Slack, "install", "C1", Some("1.0".into())).unwrap()
}
fn options() -> SlackPostOptions {
    SlackPostOptions {
        metadata: Some(SlackMessageMetadata {
            event_type: "host_reply".into(),
            event_payload: BTreeMap::from([("input".into(), json!("input-a"))]),
        }),
    }
}

#[derive(Default)]
struct Observer {
    references: Mutex<Vec<MessageRef>>,
    refuse: bool,
}
#[async_trait]
impl ReceiptObserver for Observer {
    async fn confirmed(&self, reference: &MessageRef) -> Result<()> {
        self.references.lock().unwrap().push(reference.clone());
        if self.refuse {
            Err(Error::DeliveryUnknown)
        } else {
            Ok(())
        }
    }
}

#[tokio::test]
async fn observer_failure_stops_before_the_next_remote_part() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2.0"})),
        (200, json!({"ok":true,"ts":"3.0"})),
    ])
    .await;
    let observer = Observer {
        refuse: true,
        ..Default::default()
    };
    let error = slack()
        .api_origin(&server.origin)
        .unwrap()
        .post_observed(
            &target(),
            Content::Text("x".repeat(8000)),
            &options(),
            &observer,
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::PartialDelivery { confirmed, source } if confirmed.len()==1 && matches!(*source, Error::DeliveryUnknown))
    );
    assert_eq!(observer.references.lock().unwrap()[0].id, "2.0");
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn grouped_markdown_preserves_the_full_host_budget_and_every_receipt() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2.0"})),
        (200, json!({"ok":true,"ts":"3.0"})),
    ])
    .await;
    let observer = Observer::default();
    let text = "x".repeat(MAX_MARKDOWN_CHARS);
    let receipt = slack()
        .api_origin(&server.origin)
        .unwrap()
        .post_markdown(&target(), &text, &options(), Some(&observer))
        .await
        .unwrap();
    assert_eq!(receipt.messages, *observer.references.lock().unwrap());
    assert_eq!(receipt.messages.len(), 2);
    let requests = server.requests.lock().unwrap();
    let payloads = requests
        .iter()
        .map(|request| serde_json::from_slice::<Value>(&request.body).unwrap())
        .collect::<Vec<_>>();
    let mut combined = String::new();
    for payload in &payloads {
        let blocks = payload["blocks"].as_array().unwrap();
        assert!(blocks.len() <= 50);
        assert_eq!(payload["text"].as_str().unwrap().chars().count(), 3000);
        assert_eq!(payload["metadata"]["event_payload"]["input"], "input-a");
        assert_eq!(payload["thread_ts"], "1.0");
        assert_eq!(payload["unfurl_links"], false);
        for block in blocks {
            assert!(block["text"].as_str().unwrap().chars().count() <= 12000);
            combined.push_str(block["text"].as_str().unwrap());
        }
    }
    assert_eq!(combined, text);
}

#[tokio::test]
async fn rejected_large_markdown_falls_back_without_silent_text_truncation() {
    let server = Server::start(vec![
        (200, json!({"ok":false,"error":"invalid_blocks"})),
        (200, json!({"ok":true,"ts":"2.0"})),
        (200, json!({"ok":true,"ts":"3.0"})),
        (200, json!({"ok":true,"ts":"4.0"})),
    ])
    .await;
    let text = "x".repeat(105000);
    let observer = Observer::default();
    let receipt = slack()
        .api_origin(&server.origin)
        .unwrap()
        .post_markdown(&target(), &text, &options(), Some(&observer))
        .await
        .unwrap();
    assert_eq!(receipt.messages.len(), 3);
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    let mut plain = String::new();
    for request in &requests[1..] {
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        assert!(payload.get("blocks").is_none());
        assert_eq!(payload["mrkdwn"], false);
        assert_eq!(payload["metadata"]["event_payload"]["input"], "input-a");
        let part = payload["text"].as_str().unwrap();
        assert!(part.chars().count() <= 40000);
        plain.push_str(part);
    }
    assert_eq!(plain.replace('\n', ""), text);
}

#[tokio::test]
async fn ambiguity_does_not_fall_back_or_call_an_observer_for_an_unconfirmed_part() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"2.0"})),
        (503, json!({"ok":false,"error":"internal_error"})),
    ])
    .await;
    let observer = Arc::new(Observer::default());
    let error = slack()
        .api_origin(&server.origin)
        .unwrap()
        .post_observed(
            &target(),
            Content::Text("x".repeat(8000)),
            &options(),
            observer.as_ref(),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::PartialDelivery { confirmed, source } if confirmed.len()==1 && matches!(*source, Error::DeliveryUnknown))
    );
    assert_eq!(observer.references.lock().unwrap().len(), 1);
    assert_eq!(server.requests.lock().unwrap().len(), 2);
}

#[test]
fn large_reply_limits_and_unrepresentable_fences_fail_before_network_or_keep_literal_text() {
    assert!(markdown_payloads("").is_err());
    assert!(markdown_payloads(&"x".repeat(MAX_MARKDOWN_CHARS + 1)).is_err());
    let literal = format!("```{}\n{}", "x".repeat(200), "🦀".repeat(15000));
    let payloads = markdown_payloads(&literal).unwrap();
    assert_eq!(
        payloads
            .iter()
            .map(|payload| payload["text"].as_str().unwrap())
            .collect::<String>(),
        literal
    );
    assert!(
        payloads
            .iter()
            .all(|payload| payload["mrkdwn"] == false && payload.get("blocks").is_none())
    );
    assert!(channelkit::split_text_bounded("x", 1, 4 * 1024 * 1024 + 1).is_err());
    assert!(channelkit::split_markdown_bounded("x", 12000, 4 * 1024 * 1024 + 1).is_err());
}
