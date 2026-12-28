use aws_lc_rs::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use channelkit::*;
use channelkit_discord::{Discord, Interaction, InteractionStore, MemoryInteractions};
use channelkit_test_support::{Server, TestToken};
use serde_json::{Value, json};
use std::sync::Arc;
fn new_pair() -> Ed25519KeyPair {
    Ed25519KeyPair::from_pkcs8(
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .unwrap()
            .as_ref(),
    )
    .unwrap()
}
fn adapter(pair: &Ed25519KeyPair) -> Discord {
    Discord::new(
        "install",
        "1",
        "2",
        "3",
        "synthetic",
        &hex::encode(pair.public_key().as_ref()),
    )
    .unwrap()
    .transport(Arc::new(channelkit::http::ReqwestTransport::new().unwrap()))
    .token_provider(Arc::new(TestToken("synthetic")))
    .clock(Arc::new(|| 1000))
}
fn key() -> ConversationKey {
    ConversationKey::new(Provider::Discord, "install", "4", None).unwrap()
}
fn signed(pair: &Ed25519KeyPair, body: Value, time: &str) -> WebhookRequest {
    let body = body.to_string().into_bytes();
    let mut bytes = time.as_bytes().to_vec();
    bytes.extend_from_slice(&body);
    let signature = pair.sign(&bytes);
    WebhookRequest::post(body)
        .header("x-signature-timestamp", time)
        .header("x-signature-ed25519", hex::encode(signature.as_ref()))
}
fn command() -> Value {
    json!({"id":"10","application_id":"1","guild_id":"2","channel_id":"4","member":{"user":{"id":"5","username":"human"}},"type":2,"token":"synthetic-interaction","data":{"name":"ask","options":[{"name":"prompt","value":"hello"}]}})
}
fn message() -> Value {
    json!({"id":"20","channel_id":"4","guild_id":"2","author":{"id":"5","username":"human"},"content":"hello","mentions":[{"id":"3"}],"message_reference":{"message_id":"19"}})
}
fn source(adapter: &Discord, pair: &Ed25519KeyPair) -> Message {
    let ingress = adapter.receive(&signed(pair, command(), "1000")).unwrap();
    let EventKind::Message(message) = ingress.events.into_iter().next().unwrap().kind else {
        panic!()
    };
    message
}
#[test]
fn ed25519_ping_commands_actions_scopes_and_replay_window() {
    let pair = new_pair();
    let adapter = adapter(&pair);
    assert_eq!(adapter.provider(), Provider::Discord);
    assert_eq!(adapter.capabilities().history, Support::Native);
    let ping = adapter
        .receive(&signed(&pair, json!({"type":1}), "1000"))
        .unwrap();
    assert!(ping.events.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&ping.response.body).unwrap()["type"],
        1
    );
    let request = signed(&pair, command(), "1000");
    let ingress = adapter.receive(&request).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&ingress.response.body).unwrap()["type"],
        5
    );
    let EventKind::Message(message) = &ingress.events[0].kind else {
        panic!()
    };
    assert_eq!(message.reference.id, "interaction:10");
    assert!(message.mentioned && message.text.starts_with("/ask "));
    let mut button = command();
    button["type"] = json!(3);
    button["data"] = json!({"custom_id":"approve","values":["yes"]});
    button["message"] = json!({"id":"20"});
    let ingress = adapter.receive(&signed(&pair, button, "1000")).unwrap();
    let EventKind::Action(action) = &ingress.events[0].kind else {
        panic!()
    };
    assert_eq!(action.message_id.as_deref(), Some("20"));
    assert_eq!(
        serde_json::from_slice::<Value>(&ingress.response.body).unwrap()["type"],
        6
    );
    let mut bot = command();
    bot["member"]["user"]["bot"] = json!(true);
    assert!(
        adapter
            .receive(&signed(&pair, bot, "1000"))
            .unwrap()
            .events
            .is_empty()
    );
    for field in ["guild_id", "application_id"] {
        let mut body = command();
        body[field] = json!("999");
        assert!(matches!(
            adapter.receive(&signed(&pair, body, "1000")),
            Err(Error::Scope)
        ));
    }
    let mut unknown = command();
    unknown["type"] = json!(99);
    assert!(adapter.receive(&signed(&pair, unknown, "1000")).is_err());
    for time in ["699", "1301", "invalid"] {
        assert!(matches!(
            adapter.receive(&signed(&pair, command(), time)),
            Err(Error::Authentication)
        ));
    }
    let mut tampered = request.clone();
    tampered.body.push(b' ');
    assert!(adapter.receive(&tampered).is_err());
    let other = new_pair();
    assert!(adapter.receive(&signed(&other, command(), "1000")).is_err());
    for header in ["bad", ""] {
        let bad = request.clone().header("x-signature-ed25519", header);
        assert!(adapter.receive(&bad).is_err());
    }
    let mut bad = request.clone();
    bad.headers.clear();
    assert!(adapter.receive(&bad).is_err());
    let mut bad = request;
    bad.method = "GET".into();
    assert!(adapter.receive(&bad).is_err());
    for key in ["bad", "abcd"] {
        assert!(Discord::new("i", "1", "2", "3", "t", key).is_err());
    }
}
#[test]
fn gateway_dispatches_normalize_lifecycle_and_feedback_without_starting_a_client() {
    let pair = new_pair();
    let adapter = adapter(&pair);
    for event in ["MESSAGE_CREATE", "MESSAGE_UPDATE", "MESSAGE_DELETE"] {
        let output = adapter
            .receive_gateway_dispatch("session", 1, event, &message())
            .unwrap();
        assert_eq!(output.len(), 1);
    }
    let EventKind::Message(message) = adapter
        .receive_gateway_dispatch("session", 2, "MESSAGE_CREATE", &message())
        .unwrap()
        .remove(0)
        .kind
    else {
        panic!()
    };
    assert!(message.mentioned);
    assert_eq!(message.reply_to.as_deref(), Some("19"));
    for emoji in [
        json!({"name":"👍","id":null}),
        json!({"name":"custom","id":"88"}),
    ] {
        for event in ["MESSAGE_REACTION_ADD", "MESSAGE_REACTION_REMOVE"] {
            let output=adapter.receive_gateway_dispatch("session",3,event,&json!({"guild_id":"2","channel_id":"4","message_id":"20","user_id":"5","emoji":emoji})).unwrap();
            assert!(matches!(output[0].kind, EventKind::Reaction(_)));
        }
    }
    assert!(
        adapter
            .receive_gateway_dispatch("", 0, "MESSAGE_CREATE", &json!({}))
            .is_err()
    );
    assert!(
        adapter
            .receive_gateway_dispatch("s", 0, "MESSAGE_CREATE", &json!({"guild_id":"other"}))
            .is_err()
    );
    assert!(
        adapter
            .receive_gateway_dispatch(
                "s",
                0,
                "MESSAGE_UPDATE",
                &json!({"guild_id":"2","content":"partial"})
            )
            .is_err()
    );
    let mut bot = super_message();
    bot["author"]["id"] = json!("3");
    assert!(
        adapter
            .receive_gateway_dispatch("s", 0, "MESSAGE_CREATE", &bot)
            .unwrap()
            .is_empty()
    );
    assert!(
        adapter
            .receive_gateway_dispatch(
                "s",
                0,
                "MESSAGE_REACTION_ADD",
                &json!({"guild_id":"2","user_id":"3"})
            )
            .unwrap()
            .is_empty()
    );
    assert!(
        adapter
            .receive_gateway_dispatch("s", 0, "UNKNOWN", &json!({"guild_id":"2"}))
            .unwrap()
            .is_empty()
    );
}
fn super_message() -> Value {
    message()
}
#[tokio::test]
async fn loopback_rest_interaction_replies_crud_reactions_typing_and_history() {
    let pair = new_pair();
    let mut responses = vec![(200, json!({"id":"21"}))];
    for write in [
        json!({"id":"22"}),
        json!({"id":"23"}),
        json!({}),
        Value::Null,
        Value::Null,
        Value::Null,
        Value::Null,
        json!([message()]),
    ] {
        responses.extend([(200, json!({"guild_id":"2"})), (200, write)]);
    }
    let server = Server::start(responses).await;
    let adapter = adapter(&pair).api_origin(&server.origin).unwrap();
    let source = source(&adapter, &pair);
    let receipt = adapter
        .reply(&source, Content::Text("interaction response".into()))
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "21");
    let receipt = adapter
        .post(
            &key(),
            Content::Card(Card {
                title: "Approval".into(),
                body: "Continue?".into(),
                actions: vec![Button::new("approve", "Approve")],
            }),
        )
        .await
        .unwrap();
    let target = &receipt.messages[0];
    let gateway = adapter
        .receive_gateway_dispatch("s", 1, "MESSAGE_CREATE", &message())
        .unwrap();
    let EventKind::Message(message) = &gateway[0].kind else {
        panic!()
    };
    adapter
        .reply(message, Content::Text("reply".into()))
        .await
        .unwrap();
    adapter
        .edit(target, Content::Text("edited".into()))
        .await
        .unwrap();
    adapter.react(target, Some("👍")).await.unwrap();
    adapter.remove_reaction(target, "👍").await.unwrap();
    adapter.delete(target).await.unwrap();
    adapter.typing(target).await.unwrap();
    let page = adapter.history(&key(), Some("99"), 1).await.unwrap();
    assert!(page.native && !page.complete);
    assert_eq!(page.next_cursor.as_deref(), Some("20"));
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests[0].path,
        "/webhooks/1/synthetic-interaction/messages/@original"
    );
    let card: Value = serde_json::from_slice(&requests[2].body).unwrap();
    assert_eq!(
        card["components"][0]["components"][0]["custom_id"],
        "approve"
    );
    assert_eq!(card["allowed_mentions"]["parse"], json!([]));
    assert!(requests.iter().any(|r| r.path.contains("%F0%9F%91%8D")));
    assert_eq!(requests.len(), 17);
}
#[tokio::test]
async fn expiry_capacity_invalid_output_and_foreign_channels() {
    let pair = new_pair();
    let adapter = adapter(&pair);
    let source = source(&adapter, &pair);
    let expired = adapter.clone().clock(Arc::new(|| 2000));
    assert!(matches!(
        expired.reply(&source, Content::Text("x".into())).await,
        Err(Error::ReplyWindowClosed)
    ));
    let missing = Message {
        reference: MessageRef {
            id: "interaction:missing".into(),
            ..source.reference.clone()
        },
        ..source.clone()
    };
    assert!(
        adapter
            .reply(&missing, Content::Text("x".into()))
            .await
            .is_err()
    );
    let wrong = Message {
        reference: MessageRef {
            conversation: ConversationKey {
                channel: "99".into(),
                ..key()
            },
            ..source.reference.clone()
        },
        ..source
    };
    assert!(matches!(
        adapter.reply(&wrong, Content::Text("x".into())).await,
        Err(Error::Scope)
    ));
    for content in [
        Content::Text("x".repeat(2001)),
        Content::Card(Card {
            title: "x".repeat(257),
            body: "body".into(),
            actions: vec![],
        }),
        Content::Card(Card {
            title: "ok".into(),
            body: "body".into(),
            actions: vec![Button::new("x".repeat(101), "label")],
        }),
    ] {
        assert!(adapter.post(&key(), content).await.is_err());
    }
    let reference = MessageRef {
        conversation: key(),
        id: "20".into(),
    };
    assert!(adapter.react(&reference, None).await.is_err());
    assert!(adapter.remove_reaction(&reference, "").await.is_err());
    assert!(adapter.history(&key(), None, 0).await.is_err());
    let bad = ConversationKey {
        thread: Some("native-channel-instead".into()),
        ..key()
    };
    assert!(adapter.post(&bad, Content::Text("x".into())).await.is_err());
    let server = Server::start(vec![(200, json!({"guild_id":"other"}))]).await;
    let adapter = adapter.api_origin(&server.origin).unwrap();
    assert!(matches!(
        adapter.post(&key(), Content::Text("x".into())).await,
        Err(Error::Scope)
    ));
    let store = MemoryInteractions::default();
    for i in 0..1024 {
        store
            .put(
                &i.to_string(),
                Interaction {
                    token: "synthetic".into(),
                    channel: "4".into(),
                    expires: 2000,
                },
                1000,
            )
            .unwrap();
    }
    assert!(
        store
            .put(
                "full",
                Interaction {
                    token: "s".into(),
                    channel: "4".into(),
                    expires: 2000
                },
                1000
            )
            .is_err()
    );
    assert!(store.get("missing").unwrap().is_none());
    store
        .put(
            "cleared",
            Interaction {
                token: "s".into(),
                channel: "4".into(),
                expires: 3000,
            },
            2000,
        )
        .unwrap();
}

#[tokio::test]
async fn signed_command_through_coordinator_completes_original_deferred_response() {
    let pair = new_pair();
    let server = Server::start(vec![(200, json!({"id":"21"}))]).await;
    let adapter = adapter(&pair).api_origin(&server.origin).unwrap();
    let channels = Channels::builder()
        .adapter(adapter)
        .on_new_mention(|ctx| async move {
            ctx.thread().post("Agent completed command.").await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(
            Provider::Discord,
            "install",
            &signed(&pair, command(), "1000"),
        )
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 0);
    assert_eq!(
        serde_json::from_slice::<Value>(&ingress.response.body).unwrap()["type"],
        5
    );
    for event in ingress.events {
        assert!(channels.dispatch(event).await.unwrap());
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].path,
        "/webhooks/1/synthetic-interaction/messages/@original"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap()["content"],
        "Agent completed command."
    );
}

#[tokio::test]
async fn shared_interaction_store_is_namespaced_by_host_installation() {
    let pair = new_pair();
    let store = Arc::new(MemoryInteractions::default());
    let first = adapter(&pair).interaction_store(store.clone());
    let source = source(&first, &pair);
    let second = Discord::new(
        "other",
        "1",
        "2",
        "3",
        "synthetic",
        &hex::encode(pair.public_key().as_ref()),
    )
    .unwrap()
    .clock(Arc::new(|| 1000))
    .interaction_store(store);
    let mut forged = source;
    forged.reference.conversation.installation = "other".into();
    assert!(matches!(
        second
            .reply(&forged, Content::Text("must stay isolated".into()))
            .await,
        Err(Error::ReplyWindowClosed)
    ));
}

#[test]
fn select_round_trip_and_provider_limits() {
    let pair = new_pair();
    let discord = adapter(&pair);
    let choices = |count| {
        Ui::builder()
            .heading("Target")
            .select(
                "pick",
                "Choose",
                (0..count)
                    .map(|i| Button::new(i.to_string(), format!("Option {i}")))
                    .collect::<Vec<_>>(),
                false,
            )
            .build()
            .unwrap()
    };
    let ui = choices(25);
    let plan = discord.plan_ui(&ui).unwrap();
    assert!(plan.interactions_preserved);
    assert!(plan.check(UiPolicy::RequireNative).is_err());
    assert!(discord.plan_ui(&choices(26)).is_err());
    let mut payload = command();
    payload["type"] = json!(3);
    payload["data"] = json!({"custom_id":"pick","component_type":3,"values":["21"]});
    payload["message"] = json!({"id":"20"});
    let ingress = discord.receive(&signed(&pair, payload, "1000")).unwrap();
    let EventKind::Action(action) = &ingress.events[0].kind else {
        panic!()
    };
    assert!(matches!(ui.submission(action),Ok(UiSubmission::Choice{values,..}) if values==["21"]));
}
