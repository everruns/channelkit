use channelkit::{Adapter, Content, ConversationKey, Error, MessageRef, Provider};
use channelkit_slack::Slack;
use channelkit_test_support::Server;
use serde_json::{Value, json};

fn reference() -> MessageRef {
    MessageRef {
        conversation: ConversationKey::new(Provider::Slack, "install", "D1", Some("1.0".into()))
            .unwrap(),
        id: "2.0".into(),
    }
}
fn adapter(server: &Server) -> Slack {
    Slack::new_socket_mode("install", "T1", "synthetic-token")
        .unwrap()
        .api_origin(&server.origin)
        .unwrap()
}

#[tokio::test]
async fn markdown_replacement_preserves_every_character_in_valid_bounded_blocks() {
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    let text = "é".repeat(25_000);
    adapter(&server)
        .edit(&reference(), Content::Markdown(text.clone()))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["channel"], "D1");
    assert_eq!(body["ts"], "2.0");
    let blocks = body["blocks"].as_array().unwrap();
    assert!(blocks.len() > 1 && blocks.len() <= 50);
    let mut actual = String::new();
    for block in blocks {
        let text = block["text"].as_str().unwrap();
        assert!(text.chars().count() <= 12_000);
        actual.push_str(text);
    }
    assert_eq!(actual, text);
}

#[tokio::test]
async fn plain_replacement_explicitly_removes_previous_blocks() {
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    adapter(&server)
        .edit(&reference(), Content::Text("Response retracted".into()))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["blocks"], json!([]));
    assert_eq!(body["text"], "Response retracted");
    assert_eq!(body["mrkdwn"], false);
}

#[tokio::test]
async fn definite_markdown_refusal_falls_back_in_place_without_truncating() {
    let server = Server::start(vec![
        (200, json!({"ok":false,"error":"invalid_blocks"})),
        (200, json!({"ok":true})),
    ])
    .await;
    let text = "full replacement <!subteam^unknown>";
    adapter(&server)
        .edit(&reference(), Content::Markdown(text.into()))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let body: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(body["blocks"], json!([]));
    assert_eq!(body["text"], text);
    assert_eq!(body["channel"], "D1");
    assert_eq!(body["ts"], "2.0");
}

#[tokio::test]
async fn unrepresentable_plain_replacement_is_rejected_before_network() {
    let server = Server::start(vec![]).await;
    assert!(matches!(
        adapter(&server)
            .edit(&reference(), Content::Text("x".repeat(40_001)))
            .await,
        Err(Error::InvalidInput(_))
    ));
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn unknown_or_large_refused_replacement_does_not_trigger_a_lossy_fallback() {
    for (status, response, text) in [
        (
            503,
            json!({"ok":false,"error":"internal_error"}),
            "x".repeat(30),
        ),
        (
            200,
            json!({"ok":false,"error":"invalid_blocks"}),
            "x".repeat(40_001),
        ),
    ] {
        let server = Server::start(vec![(status, response)]).await;
        assert!(
            adapter(&server)
                .edit(&reference(), Content::Markdown(text))
                .await
                .is_err()
        );
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn literal_fence_fallback_clears_blocks_and_multiple_replacements_fail_before_io() {
    let literal = format!("```{}\n{}", "a".repeat(129), "x".repeat(20_000));
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    adapter(&server)
        .edit(&reference(), Content::Markdown(literal.clone()))
        .await
        .unwrap();
    {
        let requests = server.requests.lock().unwrap();
        let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["blocks"], json!([]));
        assert_eq!(body["text"], literal);
    }
    let oversized = format!("```{}\n{}", "a".repeat(129), "x".repeat(50_000));
    assert!(matches!(
        adapter(&server)
            .edit(&reference(), Content::Markdown(oversized))
            .await,
        Err(Error::Capacity(_))
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn rejected_card_actions_are_not_removed_by_plain_fallback() {
    let server = Server::start(vec![(200, json!({"ok":false,"error":"invalid_blocks"}))]).await;
    let card = channelkit::Card::new(
        "Decision",
        "Please choose",
        vec![channelkit::Button::new("approve", "Approve")],
    )
    .unwrap();
    assert!(
        adapter(&server)
            .edit(&reference(), Content::Card(card))
            .await
            .is_err()
    );
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["blocks"][2]["elements"][0]["action_id"], "approve");
}
