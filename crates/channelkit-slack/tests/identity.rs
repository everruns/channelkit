use channelkit::{Error, http::ReqwestTransport};
use channelkit_slack::inspect_token;
use channelkit_test_support::Server;
use serde_json::{Value, json};
use std::sync::Arc;

#[tokio::test]
async fn bot_identity_is_discovered_without_an_invented_workspace_or_signing_secret() {
    let server = Server::start(vec![(
        200,
        json!({"ok":true,"team_id":"T-real","user_id":"U-bot"}),
    )])
    .await;
    let identity = inspect_token(
        "synthetic-token",
        &server.origin,
        Arc::new(ReqwestTransport::new().unwrap()),
    )
    .await
    .unwrap();
    assert_eq!(identity.team_id, "T-real");
    assert_eq!(identity.user_id, "U-bot");
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/auth.test");
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap(),
        json!({})
    );
    assert!(requests[0].headers.contains("Bearer synthetic-token"));
}

#[tokio::test]
async fn identity_scope_and_credentials_fail_before_io_or_retain_typed_provider_failures() {
    let transport = Arc::new(ReqwestTransport::new().unwrap());
    let server = Server::start(vec![]).await;
    for token in [String::new(), "x".repeat(4097)] {
        assert!(matches!(
            inspect_token(&token, &server.origin, transport.clone()).await,
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(matches!(
        inspect_token("synthetic", "http://untrusted.invalid", transport.clone()).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(server.requests.lock().unwrap().is_empty());
    for value in [
        json!({"ok":true}),
        json!({"ok":true,"team_id":"T1","user_id":""}),
        json!({"ok":true,"team_id":"x".repeat(257),"user_id":"U1"}),
    ] {
        let server = Server::start(vec![(200, value)]).await;
        assert!(matches!(
            inspect_token("synthetic", &server.origin, transport.clone()).await,
            Err(Error::InvalidResponse)
        ));
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
    let server = Server::start(vec![(200, json!({"ok":false,"error":"invalid_auth"}))]).await;
    assert!(
        matches!(inspect_token("synthetic", &server.origin, transport).await, Err(Error::Rejected { code }) if code == "invalid_auth")
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn provider_error_cannot_echo_the_presented_credential() {
    let server = Server::start(vec![(200, json!({"ok":false,"error":"privatecredential"}))]).await;
    let error = inspect_token(
        "privatecredential",
        &server.origin,
        Arc::new(ReqwestTransport::new().unwrap()),
    )
    .await
    .unwrap_err();
    assert!(!error.to_string().contains("privatecredential"));
    assert!(matches!(error, Error::Rejected { code } if code == "provider_error"));
}

#[tokio::test]
async fn native_user_and_bot_reads_put_parameters_in_get_queries() {
    let server = Server::start(vec![
        (
            200,
            json!({"ok":true,"user":{"id":"U1&other=2","profile":{"display_name":"Fixture"}}}),
        ),
        (200, json!({"ok":true,"bot":{"id":"B1"}})),
    ])
    .await;
    let slack =
        channelkit_slack::Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
            .unwrap()
            .api_origin(&server.origin)
            .unwrap();
    assert_eq!(
        slack
            .lookup_user("U1&other=2")
            .await
            .unwrap()
            .display_name
            .as_deref(),
        Some("Fixture")
    );
    slack
        .api_call(
            "bots.info",
            json!({"bot":"B1","include_locale":true}),
            false,
        )
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].headers.starts_with("GET "));
    assert_eq!(requests[0].path, "/users.info?user=U1%26other%3D2");
    assert!(requests[0].body.is_empty());
    assert!(requests[1].headers.starts_with("GET "));
    let query = url::Url::parse(&format!("http://fixture{}", requests[1].path)).unwrap();
    let parameters = query
        .query_pairs()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(parameters["bot"], "B1");
    assert_eq!(parameters["include_locale"], "true");
    assert!(requests[1].body.is_empty());
}

#[tokio::test]
async fn lookup_queries_bound_and_omit_parameters_before_io() {
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    let slack =
        channelkit_slack::Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
            .unwrap()
            .api_origin(&server.origin)
            .unwrap();
    for payload in [
        json!(null),
        json!({"user":[]}),
        json!({"user":{}}),
        json!({"user":"x".repeat(8193)}),
        serde_json::Value::Object((0..17).map(|i| (format!("field{i}"), json!(i))).collect()),
    ] {
        assert!(matches!(
            slack.api_call("users.info", payload, false).await,
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(server.requests.lock().unwrap().is_empty());
    slack
        .api_call(
            "bots.info",
            json!({"bot":"B1","unused":null,"limit":1}),
            false,
        )
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].path.contains("limit=1"));
    assert!(!requests[0].path.contains("unused"));
}

#[tokio::test]
async fn thread_history_uses_the_legacy_get_query_contract() {
    let server = Server::start(vec![(
        200,
        json!({"ok":true,"messages":[{"user":"U1","ts":"1.0","text":"root"}]}),
    )])
    .await;
    let slack =
        channelkit_slack::Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
            .unwrap()
            .api_origin(&server.origin)
            .unwrap();
    let target = channelkit::ConversationKey::new(
        channelkit::Provider::Slack,
        "install",
        "C1",
        Some("1.0".into()),
    )
    .unwrap();
    assert_eq!(
        slack
            .history_with_context(&target, None, 1)
            .await
            .unwrap()
            .messages
            .len(),
        1
    );
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].headers.starts_with("GET "));
    let url = url::Url::parse(&format!("http://fixture{}", requests[0].path)).unwrap();
    let query = url
        .query_pairs()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(query["channel"], "C1");
    assert_eq!(query["ts"], "1.0");
    assert_eq!(query["limit"], "1");
    assert!(!query.contains_key("cursor"));
    assert!(requests[0].body.is_empty());
}
