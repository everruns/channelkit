use channelkit::*;
use channelkit_test_support::Server;
use channelkit_whatsapp::WhatsApp;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
fn adapter() -> WhatsApp {
    WhatsApp::new(
        "install",
        "P1",
        "synthetic-token",
        "synthetic-secret",
        "verify",
    )
    .unwrap()
}
fn signed(value: Value) -> WebhookRequest {
    let body = value.to_string().into_bytes();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"synthetic-secret").unwrap();
    mac.update(&body);
    WebhookRequest::post(body).header(
        "x-hub-signature-256",
        format!("sha256={}", hex::encode(mac.finalize().into_bytes())),
    )
}
fn envelope(messages: Value, statuses: Value) -> Value {
    json!({"object":"whatsapp_business_account","entry":[{"id":"W1","changes":[{"field":"messages","value":{"metadata":{"phone_number_id":"P1"},"contacts":[{"wa_id":"15550001","profile":{"name":"Alice"}}],"messages":messages,"statuses":statuses}}]}]})
}
fn inbound() -> Value {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    json!({"id":"m1","from":"15550001","timestamp":now.to_string(),"type":"text","text":{"body":"hello"}})
}
fn key() -> ConversationKey {
    ConversationKey::new(Provider::Whatsapp, "install", "15550001", None).unwrap()
}
#[test]
fn get_challenge_and_post_signature_are_independent() {
    let whatsapp = adapter();
    let mut request = WebhookRequest::post(vec![]);
    request.method = "GET".into();
    request.query = std::collections::BTreeMap::from([
        ("hub.mode".into(), "subscribe".into()),
        ("hub.verify_token".into(), "verify".into()),
        ("hub.challenge".into(), "challenge".into()),
    ]);
    assert_eq!(
        whatsapp.receive(&request).unwrap().response.body,
        b"challenge"
    );
    request
        .query
        .insert("hub.verify_token".into(), "bad".into());
    assert!(matches!(
        whatsapp.receive(&request),
        Err(Error::Authentication)
    ));
    let valid = signed(envelope(json!([inbound()]), json!([])));
    assert_eq!(whatsapp.receive(&valid).unwrap().events.len(), 1);
    let mut tampered = valid.clone();
    tampered.body.push(b' ');
    assert!(whatsapp.receive(&tampered).is_err());
    let mut bad = valid.clone();
    bad.headers
        .insert("x-hub-signature-256".into(), "sha256=zz".into());
    assert!(whatsapp.receive(&bad).is_err());
    assert!(
        whatsapp
            .receive(&WebhookRequest::post(b"{}".to_vec()))
            .is_err()
    );
    assert!(
        whatsapp
            .receive(&signed(json!({"object":"other"})))
            .is_err()
    );
    let mut oversized = valid;
    oversized.body = vec![b'X'; MAX_WEBHOOK_BYTES + 1];
    assert!(matches!(
        whatsapp.receive(&oversized),
        Err(Error::Capacity(_))
    ));
}
#[test]
fn full_batch_media_actions_reactions_statuses_and_unknown_events() {
    let mut media = inbound();
    media["id"] = json!("media");
    media["type"] = json!("image");
    media["image"] = json!({"id":"F1","mime_type":"image/png"});
    let mut reaction = inbound();
    reaction["id"] = json!("reaction");
    reaction["type"] = json!("reaction");
    reaction["reaction"] = json!({"message_id":"m1","emoji":"👍"});
    let mut removed = reaction.clone();
    removed["id"] = json!("clear");
    removed["reaction"]["emoji"] = json!("");
    let mut action = inbound();
    action["id"] = json!("button");
    action["type"] = json!("interactive");
    action["interactive"] =
        json!({"type":"button_reply","button_reply":{"id":"approve","title":"Approve"}});
    let mut unknown = inbound();
    unknown["type"] = json!("future");
    let statuses = json!([{"id":"sent1","recipient_id":"15550001","status":"sent","timestamp":"1"},{"id":"sent1","recipient_id":"15550001","status":"read","timestamp":"2"},{"id":"bad1","recipient_id":"15550001","status":"failed","errors":[{"code":131047}]}]);
    let ingress = adapter()
        .receive(&signed(envelope(
            json!([inbound(), media, reaction, removed, action, unknown]),
            statuses,
        )))
        .unwrap();
    assert_eq!(ingress.events.len(), 8);
    match &ingress.events[0].kind {
        EventKind::Message(message) => {
            assert_eq!(message.author.display_name.as_deref(), Some("Alice"));
            assert!(message.direct);
        }
        _ => panic!(),
    }
    assert!(
        matches!(&ingress.events[2].kind,EventKind::Reaction(r)if matches!(r.change,ReactionChange::Set(Some(_))))
    );
    assert!(
        matches!(&ingress.events[3].kind,EventKind::Reaction(r)if matches!(r.change,ReactionChange::Set(None)))
    );
    assert!(matches!(ingress.events[4].kind, EventKind::Action(_)));
    assert!(
        matches!(&ingress.events[7].kind,EventKind::Status(s)if s.error_code.as_deref()==Some("131047"))
    );
    let mut mixed = envelope(json!([inbound()]), json!([]));
    let mut other = mixed["entry"][0].clone();
    other["changes"][0]["value"]["metadata"]["phone_number_id"] = json!("foreign");
    mixed["entry"].as_array_mut().unwrap().push(other);
    assert_eq!(adapter().receive(&signed(mixed)).unwrap().events.len(), 1);
}
#[test]
fn business_scoped_identity_and_window_boundaries() {
    let mut message = inbound();
    message.as_object_mut().unwrap().remove("from");
    message["from_user_id"] = json!("US.12345");
    let ingress = adapter()
        .receive(&signed(envelope(json!([message]), json!([]))))
        .unwrap();
    assert_eq!(ingress.events[0].conversation().channel, "US.12345");
    assert!(WhatsApp::check_reply_window(1, 86400).is_ok());
    assert!(WhatsApp::check_reply_window(1, 86401).is_err());
    assert!(WhatsApp::check_reply_window(10, 9).is_err());
    assert!(WhatsApp::new("", "P1", "token", "secret", "verify").is_err());
    assert!(adapter().api_origin("http://evil.invalid").is_err());
}
#[tokio::test]
async fn signed_inbound_through_coordinator_to_real_http_contextual_reply() {
    let server = Server::start(vec![(200, json!({"messages":[{"id":"out1"}]}))]).await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let channels = Channels::builder()
        .adapter(whatsapp)
        .on_direct_message(|ctx| async move {
            ctx.thread()
                .post(format!("echo: {}", ctx.message().text))
                .await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(
            Provider::Whatsapp,
            "install",
            &signed(envelope(json!([inbound()]), json!([]))),
        )
        .unwrap();
    channels.dispatch(ingress.events[0].clone()).await.unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/P1/messages");
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["context"]["message_id"], "m1");
    assert_eq!(body["text"]["body"], "echo: hello");
    assert_eq!(body["to"], "15550001");
    assert_eq!(body["messaging_product"], "whatsapp");
}
#[tokio::test]
async fn cards_templates_lists_reactions_and_typing() {
    let server = Server::start(vec![
        (200, json!({"messages":[{"id":"out1"}]})),
        (200, json!({"messages":[{"id":"out2"}]})),
        (200, json!({"messages":[{"id":"out3"}]})),
        (200, json!({"messages":[{"id":"out4"}]})),
        (200, json!({"messages":[{"id":"out5"}]})),
        (200, json!({"success":true})),
    ])
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let card = card! {title:"Next",body:"Choose",actions:[Button::new("yes","Yes")],}.unwrap();
    whatsapp.post(&key(), card.into()).await.unwrap();
    whatsapp
        .send_template(&key(), "hello_world", "en_US", json!([]))
        .await
        .unwrap();
    whatsapp
        .send_list(&key(), "Choose", "Options", &[Button::new("a", "A")])
        .await
        .unwrap();
    let target = MessageRef {
        conversation: key(),
        id: "m1".into(),
    };
    whatsapp.react(&target, Some("👍")).await.unwrap();
    whatsapp.react(&target, None).await.unwrap();
    whatsapp.typing(&target).await.unwrap();
    let requests = server.requests.lock().unwrap();
    let bodies = requests
        .iter()
        .map(|r| serde_json::from_slice::<Value>(&r.body).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(bodies[0]["interactive"]["type"], "button");
    assert_eq!(bodies[1]["type"], "template");
    assert_eq!(bodies[2]["interactive"]["type"], "list");
    assert_eq!(bodies[4]["reaction"]["emoji"], "");
    assert_eq!(bodies[5]["status"], "read");
    assert_eq!(bodies[5]["typing_indicator"]["type"], "text");
}
#[tokio::test]
async fn errors_splitting_unsupported_and_scope_are_honest() {
    for (status, body, expected) in [
        (400, json!({"error":{"code":131047}}), "window"),
        (400, json!({"error":{"code":190}}), "rejected"),
        (429, json!({}), "limited"),
        (503, json!({}), "unknown"),
        (200, json!({}), "unknown"),
    ] {
        let server = Server::start(vec![(status, body)]).await;
        let whatsapp = adapter().api_origin(&server.origin).unwrap();
        let error = whatsapp
            .post(&key(), Content::from("hello"))
            .await
            .err()
            .unwrap();
        match (expected, error) {
            ("window", Error::ReplyWindowClosed)
            | ("rejected", Error::Rejected { .. })
            | ("limited", Error::RateLimited { .. })
            | ("unknown", Error::DeliveryUnknown) => {}
            _ => panic!("wrong outcome"),
        };
        assert_eq!(server.requests.lock().unwrap().len(), 1);
    }
    let server = Server::start(vec![
        (200, json!({"messages":[{"id":"a"}]})),
        (200, json!({"messages":[{"id":"b"}]})),
    ])
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    assert_eq!(
        whatsapp
            .post(&key(), Content::from("🙂".repeat(4097)))
            .await
            .unwrap()
            .messages
            .len(),
        2
    );
    let target = MessageRef {
        conversation: key(),
        id: "m1".into(),
    };
    assert!(matches!(
        whatsapp.edit(&target, Content::from("no")).await,
        Err(Error::Unsupported(_))
    ));
    assert!(whatsapp.delete(&target).await.is_err());
    assert!(whatsapp.history(&key(), None, 10).await.is_err());
    let foreign = ConversationKey::new(Provider::Whatsapp, "foreign", "15550001", None).unwrap();
    assert!(matches!(
        whatsapp.post(&foreign, Content::from("no")).await,
        Err(Error::Scope)
    ));
    assert!(
        whatsapp
            .send_template(&key(), "", "en", json!([]))
            .await
            .is_err()
    );
    assert!(
        whatsapp
            .send_list(&key(), "body", "options", &[])
            .await
            .is_err()
    );
    assert!(
        whatsapp
            .send_media(&key(), "unknown", "id", None)
            .await
            .is_err()
    );
}
#[tokio::test]
async fn multipart_upload_and_media_send_use_actual_http() {
    let server = Server::start(vec![
        (200, json!({"id":"media1"})),
        (200, json!({"messages":[{"id":"sent1"}]})),
    ])
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let id = whatsapp
        .upload("hello.txt", "text/plain", b"hello")
        .await
        .unwrap();
    assert_eq!(id, "media1");
    whatsapp
        .send_media(&key(), "document", &id, Some("hello.txt"))
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap().clone();
    assert_eq!(requests[0].path, "/P1/media");
    assert!(String::from_utf8_lossy(&requests[0].body).contains("hello.txt"));
    assert!(requests[0].headers.contains("multipart/form-data"));
    assert!(
        whatsapp
            .upload("evil\r\n.txt", "text/plain", b"hello")
            .await
            .is_err()
    );
}
#[tokio::test]
async fn media_url_is_restricted_and_sizes_are_bounded() {
    let server = Server::start(vec![(200, json!({"url":"https://evil.invalid/secret"}))]).await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let attachment = Attachment {
        id: "media1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    assert!(whatsapp.download(&attachment, 1024).await.is_err());
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    assert!(whatsapp.download(&attachment, 0).await.is_err());
    let server = Server::start(vec![
        (200, json!({"messages":[{"id":"a"}]})),
        (503, json!({})),
    ])
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    assert!(matches!(
        whatsapp.post(&key(), Content::from("x".repeat(4097))).await,
        Err(Error::PartialDelivery { .. })
    ));
}

#[tokio::test]
async fn actual_media_download_scope_and_expired_context() {
    assert!(WhatsApp::from_env("").is_err());
    let listener = Server::start(vec![]).await;
    let media_url = format!("{}/download", listener.origin);
    // Both metadata and binary response use actual bounded HTTP at the configured test origin.
    let server = Server::start(vec![(200, json!({"url":media_url})), (200, json!({}))]).await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let attachment = Attachment {
        id: "media1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    // A different loopback origin is still a foreign download destination.
    assert!(whatsapp.download(&attachment, 1024).await.is_err());
    let bad = Attachment {
        id: "../secret".into(),
        name: None,
        media_type: None,
        size: None,
    };
    assert!(whatsapp.download(&bad, 1024).await.is_err());
    let mut source = match adapter()
        .receive(&signed(envelope(json!([inbound()]), json!([]))))
        .unwrap()
        .events
        .remove(0)
        .kind
    {
        EventKind::Message(m) => m,
        _ => panic!(),
    };
    source.timestamp = Some(1);
    assert!(matches!(
        whatsapp.reply(&source, Content::from("x")).await,
        Err(Error::ReplyWindowClosed)
    ));
    let server = Server::start(vec![(200, json!({"success":false}))]).await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    assert!(matches!(
        whatsapp
            .mark_read(
                &MessageRef {
                    conversation: key(),
                    id: "m1".into()
                },
                false
            )
            .await,
        Err(Error::InvalidResponse)
    ));
}
#[test]
fn list_quick_reply_system_and_incomplete_payloads() {
    let mut list = inbound();
    list["type"] = json!("interactive");
    list["interactive"] = json!({"type":"list_reply","list_reply":{"id":"a","title":"A"}});
    let mut quick = inbound();
    quick["id"] = json!("quick");
    quick["type"] = json!("button");
    quick["button"] = json!({"payload":"a","text":"A"});
    let mut system = inbound();
    system["id"] = json!("sys");
    system["type"] = json!("system");
    system["system"] = json!({"new_user_id":"US.123"});
    let ingress = adapter()
        .receive(&signed(envelope(json!([list, quick, system]), json!([]))))
        .unwrap();
    assert_eq!(ingress.events.len(), 3);
    assert!(matches!(ingress.events[2].kind, EventKind::Control { .. }));
    let mut missing = inbound();
    missing.as_object_mut().unwrap().remove("from");
    assert!(
        adapter()
            .receive(&signed(envelope(json!([missing]), json!([]))))
            .is_err()
    );
    let mut unsupported = inbound();
    unsupported["type"] = json!("interactive");
    unsupported["interactive"] = json!({"type":"future"});
    assert!(
        adapter()
            .receive(&signed(envelope(json!([unsupported]), json!([]))))
            .unwrap()
            .events
            .is_empty()
    );
    let mut bad_method = signed(envelope(json!([inbound()]), json!([])));
    bad_method.method = "DELETE".into();
    assert!(adapter().receive(&bad_method).is_err());
}
#[tokio::test]
async fn business_scoped_outbound_and_render_boundaries() {
    let server = Server::start(vec![(200, json!({"messages":[{"id":"a"}]}))]).await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let target = ConversationKey::new(Provider::Whatsapp, "install", "US.123", None).unwrap();
    whatsapp
        .post(&target, Content::Markdown("hello".into()))
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&server.requests.lock().unwrap()[0].body).unwrap();
    assert_eq!(body["recipient"], "US.123");
    assert!(body.get("to").is_none());
    let card = Card::new("a".repeat(61), "body", vec![Button::new("a", "A")]).unwrap();
    assert!(whatsapp.post(&target, card.into()).await.is_err());
    assert!(
        whatsapp
            .react(
                &MessageRef {
                    conversation: target,
                    id: "1".into()
                },
                Some(&"x".repeat(65))
            )
            .await
            .is_err()
    );
    assert!(
        whatsapp
            .upload("a", "text/plain", b"channelkit_media_v1_boundary")
            .await
            .is_err()
    );
    let server = Server::start(vec![(400, json!({"error":{"code":190}}))]).await;
    assert!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .upload("a", "text/plain", b"hello")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn downloaded_media_is_bounded_and_contextual_streams_preserve_reply() {
    let server = Server::start_with(|origin| {
        vec![
            (200, json!({"url":format!("{origin}/binary")})),
            (200, json!("media")),
        ]
    })
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    let attachment = Attachment {
        id: "media1".into(),
        name: None,
        media_type: None,
        size: None,
    };
    assert_eq!(
        whatsapp.download(&attachment, 16).await.unwrap(),
        b"\"media\""
    );
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    let server = Server::start_with(|origin| {
        vec![
            (200, json!({"url":format!("{origin}/binary")})),
            (200, json!("too much media")),
        ]
    })
    .await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .download(&attachment, 4)
            .await,
        Err(Error::Capacity(_))
    ));
    let server = Server::start_with(|origin| {
        vec![
            (200, json!({"url":format!("{origin}/binary")})),
            (404, json!({})),
        ]
    })
    .await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .download(&attachment, 16)
            .await,
        Err(Error::Rejected { .. })
    ));
    let server = Server::start(vec![(404, json!({}))]).await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .download(&attachment, 16)
            .await,
        Err(Error::Rejected { .. })
    ));
    let server = Server::start(vec![
        (200, json!({"messages":[{"id":"a"}]})),
        (200, json!({"messages":[{"id":"b"}]})),
    ])
    .await;
    let whatsapp = adapter().api_origin(&server.origin).unwrap();
    assert_eq!(whatsapp.capabilities().streaming, Support::Emulated);
    let channels = Channels::builder()
        .adapter(whatsapp)
        .on_direct_message(|ctx| async move {
            let stream = Box::pin(futures_util::stream::iter(vec![Ok("x".repeat(4097))]));
            let sent = ctx
                .thread()
                .stream(stream, CancellationToken::new())
                .await?;
            assert_eq!(sent.receipt().messages.len(), 2);
            assert!(matches!(sent.like().await, Err(Error::Unsupported(_))));
            Ok(())
        })
        .build()
        .unwrap();
    let event = channels
        .receive(
            Provider::Whatsapp,
            "install",
            &signed(envelope(json!([inbound()]), json!([]))),
        )
        .unwrap()
        .events
        .remove(0);
    assert!(channels.dispatch(event).await.unwrap());
    for request in server.requests.lock().unwrap().iter() {
        let value: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(value["context"]["message_id"], "m1");
        assert!(value["text"]["body"].as_str().unwrap().len() <= 4096);
    }
}

#[tokio::test]
async fn malformed_success_is_ambiguous_and_configuration_cannot_change_api_path() {
    let server = Server::start_raw(vec![(200, b"not JSON".to_vec())]).await;
    assert!(matches!(
        adapter()
            .api_origin(&server.origin)
            .unwrap()
            .post(&key(), Content::from("test"))
            .await,
        Err(Error::DeliveryUnknown)
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    for phone in ["../messages", "P1?query=bad", "P1#fragment"] {
        assert!(WhatsApp::new("install", phone, "test", "test", "test").is_err());
    }
    assert!(WhatsApp::new("x".repeat(257), "P1", "test", "test", "test").is_err());
    assert!(WhatsApp::new("install", "P1".repeat(130), "test", "test", "test").is_err());
}

#[tokio::test]
async fn interactive_ui_posts_one_list_and_maps_the_returned_row() {
    let server = Server::start(vec![(200, json!({"messages":[{"id":"out1"}]}))]).await;
    let wa = adapter().api_origin(&server.origin).unwrap();
    let choose = |multi| {
        Ui::builder()
            .heading("Deployment")
            .select(
                "target",
                "Choose",
                [Button::new("dev", "Development")],
                multi,
            )
            .build()
            .unwrap()
    };
    assert!(wa.plan_ui(&choose(true)).is_err());
    let ui = choose(false);
    wa.post_ui_with_policy(&key(), ui.clone(), UiPolicy::RequireInteractive)
        .await
        .unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let sent: Value = serde_json::from_slice(&requests[0].body).unwrap();
    let row = &sent["interactive"]["action"]["sections"][0]["rows"][0];
    assert_eq!(row["id"], "dev");
    let mut message = inbound();
    message["type"] = json!("interactive");
    message["interactive"] = json!({"type":"list_reply","list_reply":row});
    message["context"] = json!({"id":"out1"});
    let ingress = wa
        .receive(&signed(envelope(json!([message]), json!([]))))
        .unwrap();
    let EventKind::Action(action) = &ingress.events[0].kind else {
        panic!()
    };
    assert!(
        matches!(ui.submission(action),Ok(UiSubmission::Choice{id,values}) if id=="target"&&values==["dev"])
    );
}
