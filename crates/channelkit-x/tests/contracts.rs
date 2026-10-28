use base64::{Engine, prelude::BASE64_STANDARD};
use channelkit::*;
use channelkit_test_support::{Server, TestToken};
use channelkit_x::X;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
fn adapter() -> X {
    X::new("install", "1", "synthetic", "secret")
        .unwrap()
        .transport(Arc::new(channelkit::http::ReqwestTransport::new().unwrap()))
        .token_provider(Arc::new(TestToken("synthetic")))
}
fn key(channel: &str, thread: Option<&str>) -> ConversationKey {
    ConversationKey::new(Provider::X, "install", channel, thread.map(Into::into)).unwrap()
}
fn signed(body: Value) -> WebhookRequest {
    let bytes = body.to_string().into_bytes();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
    mac.update(&bytes);
    WebhookRequest::post(bytes).header(
        "x-twitter-webhooks-signature",
        format!(
            "sha256={}",
            BASE64_STANDARD.encode(mac.finalize().into_bytes())
        ),
    )
}
fn tweet() -> Value {
    json!({"id_str":"20","conversation_id_str":"19","user":{"id_str":"2","screen_name":"human"},"text":"@agent hello","entities":{"user_mentions":[{"id_str":"1"}]}})
}
fn dm() -> Value {
    json!({"id":"30","type":"message_create","message_create":{"sender_id":"2","target":{"recipient_id":"1"},"message_data":{"text":"private"}}})
}
#[test]
fn account_activity_crc_and_private_public_input() {
    let adapter = adapter();
    assert_eq!(adapter.provider(), Provider::X);
    assert_eq!(adapter.capabilities().edit, Support::Unsupported);
    let request = signed(
        json!({"for_user_id":"1","tweet_create_events":[tweet()],"direct_message_events":[dm()]}),
    );
    let events = adapter.receive(&request).unwrap().events;
    assert_eq!(events.len(), 2);
    let EventKind::Message(public) = &events[0].kind else {
        panic!()
    };
    assert!(!public.direct && public.mentioned);
    assert_eq!(public.reference.conversation, key("public", Some("19")));
    let EventKind::Message(private) = &events[1].kind else {
        panic!()
    };
    assert!(private.direct);
    assert_eq!(private.reference.conversation, key("dm:2", None));
    let mut crc = WebhookRequest::post(vec![]);
    crc.method = "GET".into();
    crc.query.insert("crc_token".into(), "challenge".into());
    let response = adapter.receive(&crc).unwrap();
    let data: Value = serde_json::from_slice(&response.response.body).unwrap();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
    mac.update(b"challenge");
    assert_eq!(
        data["response_token"],
        format!(
            "sha256={}",
            BASE64_STANDARD.encode(mac.finalize().into_bytes())
        )
    );
    crc.query.clear();
    assert!(adapter.receive(&crc).is_err());
    let mut bad = request.clone();
    bad.body.push(b' ');
    assert!(matches!(adapter.receive(&bad), Err(Error::Authentication)));
    assert!(adapter.receive(&WebhookRequest::post(vec![])).is_err());
    assert!(
        adapter
            .receive(&signed(json!({"for_user_id":"another"})))
            .is_err()
    );
    for header in ["bad", "sha256=not-base64"] {
        assert!(
            adapter
                .receive(
                    &WebhookRequest::post(vec![]).header("x-twitter-webhooks-signature", header)
                )
                .is_err()
        );
    }
}
#[test]
fn self_filters_replies_extended_text_and_scope() {
    let adapter = adapter();
    let mut own = tweet();
    own["user"]["id_str"] = json!("1");
    let mut unrelated = tweet();
    unrelated["entities"] = json!({});
    let mut reply = unrelated.clone();
    reply["in_reply_to_user_id_str"] = json!("1");
    reply["in_reply_to_status_id_str"] = json!("19");
    reply["extended_tweet"] = json!({"full_text":"longer text"});
    reply.as_object_mut().unwrap().remove("conversation_id_str");
    let mut own_dm = dm();
    own_dm["message_create"]["sender_id"] = json!("1");
    let mut other_dm = dm();
    other_dm["type"] = json!("other");
    let events=adapter.receive(&signed(json!({"for_user_id":"1","tweet_create_events":[own,unrelated,reply],"direct_message_events":[own_dm,other_dm]}))).unwrap().events;
    assert_eq!(events.len(), 1);
    let EventKind::Message(message) = &events[0].kind else {
        panic!()
    };
    assert_eq!(message.text, "longer text");
    assert_eq!(message.reply_to.as_deref(), Some("19"));
    let mut wrong = dm();
    wrong["message_create"]["target"]["recipient_id"] = json!("3");
    assert!(matches!(
        adapter.receive(&signed(
            json!({"for_user_id":"1","direct_message_events":[wrong]})
        )),
        Err(Error::Scope)
    ));
    let mut invalid = tweet();
    invalid["id_str"] = json!("invalid");
    assert!(
        adapter
            .receive(&signed(
                json!({"for_user_id":"1","tweet_create_events":[invalid]})
            ))
            .is_err()
    );
}
#[tokio::test]
async fn loopback_public_replies_dms_likes_and_delete() {
    let server = Server::start(vec![
        (201, json!({"data":{"id":"21"}})),
        (201, json!({"data":{"id":"22"}})),
        (201, json!({"data":{"dm_event_id":"31"}})),
        (201, json!({"data":{"liked":true}})),
        (200, json!({"data":{"liked":false}})),
        (200, json!({"data":{"deleted":true}})),
    ])
    .await;
    let adapter = adapter().api_origin(&server.origin).unwrap();
    let public = key("public", Some("19"));
    let receipt = adapter
        .post(&public, Content::Text("hello".into()))
        .await
        .unwrap();
    let mut source = match adapter
        .receive(&signed(
            json!({"for_user_id":"1","tweet_create_events":[tweet()]}),
        ))
        .unwrap()
        .events
        .remove(0)
        .kind
    {
        EventKind::Message(message) => message,
        _ => panic!(),
    };
    source.reference.id = "20".into();
    adapter
        .reply(&source, Content::Text("reply".into()))
        .await
        .unwrap();
    let private = adapter
        .post(&key("dm:2", None), Content::Text("private".into()))
        .await
        .unwrap();
    assert_eq!(private.messages[0].id, "31");
    adapter
        .react(&receipt.messages[0], Some("👍"))
        .await
        .unwrap();
    adapter.react(&receipt.messages[0], None).await.unwrap();
    adapter.delete(&receipt.messages[0]).await.unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 6);
    assert_eq!(requests[0].path, "/2/tweets");
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap()["reply"]["in_reply_to_tweet_id"],
        "19"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[1].body).unwrap()["reply"]["in_reply_to_tweet_id"],
        "20"
    );
    assert_eq!(requests[2].path, "/2/dm_conversations/with/2/messages");
    assert_eq!(requests[5].path, "/2/tweets/21");
}
#[tokio::test]
async fn unsupported_and_ambiguous_never_retried() {
    let adapter = adapter();
    for target in [
        key("other", None),
        key("dm:1", None),
        key("dm:2", Some("1")),
        key("public", Some("bad")),
        key("dm:bad", None),
    ] {
        assert!(
            adapter
                .post(&target, Content::Text("text".into()))
                .await
                .is_err()
        );
    }
    let private = MessageRef {
        conversation: key("dm:2", None),
        id: "30".into(),
    };
    assert!(adapter.react(&private, Some("👍")).await.is_err());
    assert!(adapter.delete(&private).await.is_err());
    let public = MessageRef {
        conversation: key("public", None),
        id: "20".into(),
    };
    assert!(adapter.react(&public, Some("👎")).await.is_err());
    assert!(X::new("i", "bad", "token", "secret").is_err());
    assert!(X::new("i", "1", "token", "").is_err());
    let server = Server::start(vec![
        (503, json!({})),
        (201, json!({"data":{}})),
        (429, json!({})),
    ])
    .await;
    let adapter = adapter.api_origin(&server.origin).unwrap();
    for _ in 0..2 {
        assert!(matches!(
            adapter
                .post(&public.conversation, Content::Text("x".into()))
                .await,
            Err(Error::DeliveryUnknown)
        ));
    }
    assert!(matches!(
        adapter
            .post(&public.conversation, Content::Text("x".into()))
            .await,
        Err(Error::RateLimited { .. })
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 3);
}

use std::sync::Arc;

#[test]
fn favorites_are_correlated_feedback_and_extended_mentions_are_preserved() {
    let adapter = adapter();
    let liked = json!({"id":"like-event","user":{"id_str":"2"},"favorited_status":{"id_str":"20","user":{"id_str":"1"}}});
    let mut self_like = liked.clone();
    self_like["user"]["id_str"] = json!("1");
    let mut unrelated = liked.clone();
    unrelated["favorited_status"]["user"]["id_str"] = json!("3");
    let output = adapter
        .receive(&signed(
            json!({"for_user_id":"1","favorite_events":[liked,self_like,unrelated]}),
        ))
        .unwrap();
    assert_eq!(output.events.len(), 1);
    let EventKind::Reaction(reaction) = &output.events[0].kind else {
        panic!()
    };
    assert_eq!(reaction.change, ReactionChange::Added("👍".into()));
    let target = MessageRef {
        conversation: key("public", Some("19")),
        id: "20".into(),
    };
    assert_eq!(
        reaction.feedback_for(&target).unwrap().value,
        Some(FeedbackValue::Positive)
    );
    let mut long = tweet();
    long["entities"] = json!({});
    long["extended_tweet"] = json!({"full_text":"long post ending in @agent","entities":{"user_mentions":[{"id_str":"1"}]}});
    assert_eq!(
        adapter
            .receive(&signed(
                json!({"for_user_id":"1","tweet_create_events":[long]})
            ))
            .unwrap()
            .events
            .len(),
        1
    );
}

#[tokio::test]
async fn signed_public_mention_through_coordinator_replies_to_source_instead_of_root() {
    let server = Server::start(vec![(201, json!({"data":{"id":"21"}}))]).await;
    let channels = Channels::builder()
        .adapter(adapter().api_origin(&server.origin).unwrap())
        .on_new_mention(|ctx| async move {
            ctx.thread().post("Agent reply.").await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(
            Provider::X,
            "install",
            &signed(json!({"for_user_id":"1","tweet_create_events":[tweet()]})),
        )
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 0);
    for event in ingress.events {
        assert!(channels.dispatch(event).await.unwrap());
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let request: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(request["reply"]["in_reply_to_tweet_id"], "20");
    assert_eq!(request["text"], "Agent reply.");
}
