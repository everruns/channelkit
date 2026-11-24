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
