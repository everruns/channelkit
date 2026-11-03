use super::*;
use channelkit_test_support::Server;
use std::time::Duration;

fn config(provider: &str, origin: Option<&str>) -> Value {
    if provider == "slack" {
        json!({"provider":"slack","installation":"test","team_id":"T1","token":"synthetic-token","signing_secret":"synthetic-secret","api_origin":origin})
    } else {
        json!({"provider":"whatsapp","installation":"test","phone_number_id":"123","token":"synthetic-token","app_secret":"synthetic-secret","verify_token":"verify","api_origin":origin})
    }
}
fn key(provider: &str) -> Value {
    json!({"provider":provider,"installation":"test","channel":"15550001","thread":null})
}
#[test]
fn bounded_configuration_and_utilities() {
    for provider in ["slack", "whatsapp"] {
        let adapter = NativeAdapter::new(&config(provider, None).to_string()).unwrap();
        assert_eq!(adapter.metadata()["provider"], provider);
        assert!(adapter.metadata().get("capabilities").is_some());
        let adapter =
            NativeAdapter::new(&config(provider, Some("https://example.com")).to_string()).unwrap();
        assert_eq!(adapter.metadata()["installation"], "test");
        let bad = config(provider, Some("http://example.com"));
        assert!(NativeAdapter::new(&bad.to_string()).is_err());
        let mut bad = config(provider, None);
        bad["installation"] = json!("");
        assert!(NativeAdapter::new(&bad.to_string()).is_err());
    }
    for bad in [
        "{}",
        "not JSON synthetic-secret",
        r#"{"provider":"unknown"}"#,
    ] {
        assert_eq!(
            error_value(&NativeAdapter::new(bad).err().unwrap())["code"],
            "InvalidInput"
        );
    }
    let mut bad = config("slack", None);
    bad["extra"] = json!("synthetic-secret");
    assert!(NativeAdapter::new(&bad.to_string()).is_err());
    assert!(matches!(
        NativeAdapter::new(&" ".repeat(MAX_JSON_BYTES + 1)),
        Err(Error::Capacity(_))
    ));
    assert_eq!(
        utility("conversation", &key("slack").to_string()).unwrap(),
        key("slack")
    );
    assert!(
        utility(
            "conversation",
            &json!({"provider":"slack","installation":"","channel":"x"}).to_string()
        )
        .is_err()
    );
    assert!(utility("conversation", &key("excluded").to_string()).is_err());
    assert_eq!(
        utility("content", r#"{"Text":"hello"}"#).unwrap(),
        json!({"Text":"hello"})
    );
    assert!(utility("content", r#"{"Text":""}"#).is_err());
    assert_eq!(
        utility("split_text", r#"{"text":"a🦀b","max_chars":2}"#).unwrap(),
        json!(["a🦀", "b"])
    );
    assert!(utility("split_text", r#"{"text":"a","max_chars":0}"#).is_err());
    assert!(utility("split_text", "{}").is_err());
    assert!(utility("unknown", "{}").is_err());
}
#[test]
fn ingress_limits_authentication_and_whatsapp_verification() {
    let slack = NativeAdapter::new(&config("slack", None).to_string()).unwrap();
    assert!(matches!(
        slack.receive(&vec![0; MAX_WEBHOOK_BYTES + 1], "{}"),
        Err(Error::Capacity(_))
    ));
    assert!(matches!(
        slack.receive(b"{}", "{}"),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        slack.receive(b"{}", r#"{"method":"POST"}"#),
        Err(Error::Authentication)
    ));
    let whatsapp = NativeAdapter::new(&config("whatsapp", None).to_string()).unwrap();
    let verification = json!({"method":"GET","query":{"hub.mode":"subscribe","hub.verify_token":"verify","hub.challenge":"challenge"}});
    let ingress = whatsapp.receive(b"", &verification.to_string()).unwrap();
    assert_eq!(ingress["response"]["status"], 200);
    assert_eq!(ingress["response"]["body"], json!(b"challenge".to_vec()));
    assert_eq!(ingress["events"], json!([]));
    assert!(whatsapp.receive(b"{}", r#"{"method":"POST"}"#).is_err());
}
#[tokio::test]
async fn slack_all_operations_use_the_shared_rust_adapter() {
    let server = Server::start(vec![
        (200, json!({"ok":true,"ts":"1"})),
        (200, json!({"ok":true,"ts":"2"})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true})),
        (200, json!({"ok":true,"messages":[],"has_more":false})),
        (200, json!({"ok":true})),
    ])
    .await;
    let adapter = NativeAdapter::new(&config("slack", Some(&server.origin)).to_string()).unwrap();
    let target = key("slack");
    let mut threaded = target.clone();
    threaded["thread"] = json!("1");
    let reference = json!({"conversation":target,"id":"1"});
    let source = json!({"reference":{"conversation":threaded,"id":"1"},"author":{"id":"U1","display_name":null,"is_bot":false},"text":"hi","attachments":[],"direct":false,"mentioned":true,"reply_to":null,"timestamp":null});
    for op in [
        json!({"operation":"post","target":target,"content":{"Text":"hello"}}),
        json!({"operation":"reply","source":source,"content":{"Text":"reply"}}),
        json!({"operation":"react","target":reference,"emoji":"👍"}),
        json!({"operation":"edit","target":reference,"content":{"Text":"edited"}}),
        json!({"operation":"delete","target":reference}),
        json!({"operation":"history","target":target,"limit":5}),
        json!({"operation":"typing","target":{"conversation":threaded,"id":"1"}}),
    ] {
        adapter.call(&op.to_string()).await.unwrap();
    }
    {
        let capture = server.requests.lock().unwrap();
        assert_eq!(capture.len(), 7);
        assert!(capture[0].headers.contains("Bearer synthetic-token"));
        assert!(capture[1].path.ends_with("chat.postMessage"));
        assert_eq!(
            serde_json::from_slice::<Value>(&capture[1].body).unwrap()["thread_ts"],
            "1"
        );
    }
    assert!(matches!(
        adapter.call(r#"{"operation":"unknown"}"#).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(adapter.call(&json!({"operation":"template","target":target,"name":"hello","language":"en","components":[]}).to_string()).await, Err(Error::Unsupported(_))));
    let mut other = target;
    other["installation"] = json!("other");
    assert!(matches!(
        adapter
            .call(&json!({"operation":"post","target":other,"content":{"Text":"hi"}}).to_string())
            .await,
        Err(Error::Scope)
    ));
}
#[tokio::test]
async fn whatsapp_template_and_provider_failures_are_not_retried() {
    let server = Server::start(vec![
        (200, json!({"messages":[{"id":"wamid.1"}]})),
        (500, json!({"error":"synthetic-secret"})),
    ])
    .await;
    let adapter =
        NativeAdapter::new(&config("whatsapp", Some(&server.origin)).to_string()).unwrap();
    let operation = json!({"operation":"template","target":key("whatsapp"),"name":"hello_world","language":"en_US","components":[]});
    assert_eq!(
        adapter.call(&operation.to_string()).await.unwrap()["messages"][0]["id"],
        "wamid.1"
    );
    let error = adapter.call(&operation.to_string()).await.unwrap_err();
    assert_eq!(error_value(&error)["code"], "DeliveryUnknown");
    assert!(!envelope(Err(error)).contains("synthetic-secret"));
    assert_eq!(server.requests.lock().unwrap().len(), 2);
}
#[test]
fn every_error_has_a_safe_classification_and_recovery_details() {
    let errors = [
        Error::InvalidInput("test"),
        Error::Authentication,
        Error::Scope,
        Error::Unsupported("test"),
        Error::Capacity("test"),
        Error::Rejected {
            code: "synthetic-secret".into(),
        },
        Error::RateLimited {
            retry_after: Duration::from_millis(1250),
        },
        Error::Transport,
        Error::DeliveryUnknown,
        Error::Cancelled,
        Error::DeadlineExceeded,
        Error::ReplyWindowClosed,
        Error::InvalidResponse,
        Error::Handler(std::io::Error::other("synthetic-secret").into()),
        Error::Observed(Arc::new(Error::Scope)),
    ];
    for error in errors {
        let value = error_value(&error);
        assert!(value["code"].is_string());
        assert!(!value.to_string().contains("synthetic-secret"));
        let encoded: Value = serde_json::from_str(&envelope(Err(error))).unwrap();
        assert_eq!(encoded["ok"], false);
    }
    assert_eq!(
        error_value(&Error::RateLimited {
            retry_after: Duration::from_millis(1250)
        })["retry_after_ms"],
        1250
    );
    let confirmed = MessageRef {
        conversation: ConversationKey::new(Provider::Slack, "test", "C1", None).unwrap(),
        id: "1".into(),
    };
    let partial = error_value(&Error::PartialDelivery {
        confirmed: vec![confirmed],
        source: Box::new(Error::DeliveryUnknown),
    });
    assert_eq!(partial["confirmed"][0]["id"], "1");
    assert_eq!(partial["source"]["code"], "DeliveryUnknown");
    assert_eq!(
        serde_json::from_str::<Value>(&envelope(Ok(json!(42)))).unwrap()["value"],
        42
    );
}
