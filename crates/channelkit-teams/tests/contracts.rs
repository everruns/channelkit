use aws_lc_rs::{
    rand::SystemRandom,
    rsa::KeySize,
    signature::{KeyPair, RSA_PKCS1_SHA256, RsaKeyPair},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD as B64};
use channelkit::http::{Request, Response, Transport};
use channelkit::*;
use channelkit_teams::{SigningKeys, Teams};
use channelkit_test_support::{Server, TestToken};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
fn pair() -> &'static RsaKeyPair {
    static KEY: OnceLock<RsaKeyPair> = OnceLock::new();
    KEY.get_or_init(|| RsaKeyPair::generate(KeySize::Rsa2048).unwrap())
}
// Extract the two public INTEGERs from the generated RFC8017 DER fixture.
fn tlv(bytes: &[u8], offset: &mut usize) -> Vec<u8> {
    *offset += 1;
    let mut len = usize::from(bytes[*offset]);
    *offset += 1;
    if len & 128 != 0 {
        let count = len & 127;
        len = 0;
        for _ in 0..count {
            len = (len << 8) | usize::from(bytes[*offset]);
            *offset += 1;
        }
    }
    let value = bytes[*offset..*offset + len].to_vec();
    *offset += len;
    value
}
fn jwks() -> Value {
    let der = pair().public_key().as_ref();
    let sequence = tlv(der, &mut 0);
    let mut offset = 0;
    let modulus = tlv(&sequence, &mut offset);
    let exponent = tlv(&sequence, &mut offset);
    let modulus = modulus.strip_prefix(&[0]).unwrap_or(&modulus);
    json!({"keys":[{"kid":"test","kty":"RSA","alg":"RS256","use":"sig","n":B64.encode(modulus),"e":B64.encode(exponent),"endorsements":["msteams"]}]})
}
fn keys() -> SigningKeys {
    SigningKeys::from_trusted_json(jwks().to_string().as_bytes(), 1000).unwrap()
}
fn adapter(service: &str) -> Teams {
    Teams::new("install", "app", "tenant", service, "synthetic", keys())
        .unwrap()
        .transport(Arc::new(channelkit::http::ReqwestTransport::new().unwrap()))
        .token_provider(Arc::new(TestToken("synthetic")))
        .clock(Arc::new(|| 1000))
}
fn key() -> ConversationKey {
    ConversationKey::new(Provider::Teams, "install", "conversation", None).unwrap()
}
fn body(service: &str) -> Value {
    json!({"id":"message","type":"message","serviceUrl":service,"channelId":"msteams","channelData":{"tenant":{"id":"tenant"}},"conversation":{"id":"conversation","conversationType":"personal"},"from":{"id":"human","name":"Human"},"text":"hello","entities":[{"type":"mention","mentioned":{"id":"28:app"}}]})
}
fn claims(service: &str) -> Value {
    json!({"iss":"https://api.botframework.com","aud":"app","exp":2000,"nbf":900,"serviceurl":service})
}
fn signed_with(body: Value, header: Value, claims: Value) -> WebhookRequest {
    let signed = format!(
        "{}.{}",
        B64.encode(header.to_string()),
        B64.encode(claims.to_string())
    );
    let mut signature = vec![0; pair().public_modulus_len()];
    pair()
        .sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            signed.as_bytes(),
            &mut signature,
        )
        .unwrap();
    WebhookRequest::post(body.to_string().into_bytes()).header(
        "authorization",
        format!("Bearer {signed}.{}", B64.encode(signature)),
    )
}
fn signed(body: Value, service: &str) -> WebhookRequest {
    signed_with(body, json!({"alg":"RS256","kid":"test"}), claims(service))
}
#[test]
fn authenticated_activity_actions_lifecycle_and_reactions() {
    let service = "https://smba.trafficmanager.net/teams";
    let adapter = adapter(service);
    assert_eq!(adapter.provider(), Provider::Teams);
    assert_eq!(adapter.capabilities().reactions, Support::Conditional);
    for kind in ["message", "messageUpdate", "messageDelete", "unknown"] {
        let mut body = body(service);
        body["type"] = json!(kind);
        body["replyToId"] = json!("original");
        let ingress = adapter.receive(&signed(body, service)).unwrap();
        assert_eq!(ingress.events.len(), usize::from(kind != "unknown"));
        if kind == "message" {
            let EventKind::Message(message) = &ingress.events[0].kind else {
                panic!()
            };
            assert!(message.direct && message.mentioned);
            assert_eq!(message.reply_to.as_deref(), Some("original"));
        }
    }
    for invoke in [false, true] {
        let mut body = body(service);
        body["type"] = json!(if invoke { "invoke" } else { "message" });
        body["replyToId"] = json!("card");
        body["value"] = if invoke {
            json!({"action":{"data":{"action_id":"approve"}}})
        } else {
            json!({"action_id":"approve"})
        };
        let ingress = adapter.receive(&signed(body, service)).unwrap();
        let EventKind::Action(action) = &ingress.events[0].kind else {
            panic!()
        };
        assert_eq!(action.id, "approve");
        assert_eq!(action.actor.id, "human");
        assert_eq!(action.message_id.as_deref(), Some("card"));
    }
    let mut reaction = body(service);
    reaction["type"] = json!("messageReaction");
    reaction["replyToId"] = json!("original");
    reaction["reactionsAdded"] = json!([{"type":"like"},{"type":"heart"}]);
    reaction["reactionsRemoved"] = json!([{"type":"1f440_eyes"}]);
    let events = adapter.receive(&signed(reaction, service)).unwrap().events;
    assert_eq!(events.len(), 3);
    let EventKind::Reaction(reaction) = &events[0].kind else {
        panic!()
    };
    assert_eq!(reaction.change, ReactionChange::Added("👍".into()));
    assert_eq!(reaction.target.id, "original");
    assert_ne!(events[0].id, events[1].id);
    for kind in ["message", "messageReaction"] {
        let mut own = body(service);
        own["type"] = json!(kind);
        own["from"]["id"] = json!("28:app");
        assert!(
            adapter
                .receive(&signed(own, service))
                .unwrap()
                .events
                .is_empty()
        );
    }
}
#[test]
fn rejects_wrong_signature_issuer_audience_lifetime_service_tenant_endorsements_and_stale_keys() {
    let service = "https://smba.trafficmanager.net/teams";
    let adapter = adapter(service);
    for (field, value) in [
        ("iss", json!("attacker")),
        ("aud", json!("other")),
        ("exp", json!(600)),
        ("nbf", json!(1400)),
        ("serviceurl", json!("https://attacker.invalid")),
        ("exp", Value::Null),
        ("exp", json!(800)),
        ("nbf", Value::Null),
    ] {
        let mut claims = claims(service);
        claims[field] = value;
        assert!(matches!(
            adapter.receive(&signed_with(
                body(service),
                json!({"alg":"RS256","kid":"test"}),
                claims
            )),
            Err(Error::Authentication)
        ));
    }
    for header in [
        json!({"alg":"none","kid":"test"}),
        json!({"alg":"RS256","kid":"other"}),
        json!({"alg":"RS256","kid":"test","crit":["b64"]}),
    ] {
        assert!(
            adapter
                .receive(&signed_with(body(service), header, claims(service)))
                .is_err()
        );
    }
    for field in ["serviceUrl", "channelId", "channelData"] {
        let mut body = body(service);
        body[field] = Value::Null;
        assert!(matches!(
            adapter.receive(&signed(body, service)),
            Err(Error::Scope)
        ));
    }
    let request = signed(body(service), service);
    let mut forged = request.clone();
    forged
        .headers
        .insert("authorization".into(), "Bearer e30.e30.AAAA".into());
    assert!(adapter.receive(&forged).is_err());
    for auth in ["", "Bearer bad", "Bearer %.e30.AAAA", "Basic token"] {
        assert!(
            adapter
                .receive(&request.clone().header("authorization", auth))
                .is_err()
        );
    }
    for now in [999, 87400] {
        assert!(
            adapter
                .clone()
                .clock(Arc::new(move || now))
                .receive(&request)
                .is_err()
        );
    }
    let mut doc = jwks();
    doc["keys"][0]["endorsements"] = json!([]);
    let keys = SigningKeys::from_trusted_json(doc.to_string().as_bytes(), 1000).unwrap();
    assert!(adapter.signing_keys(keys).receive(&request).is_err());
}
#[test]
fn signing_key_documents_are_bounded_and_validated() {
    for document in [
        json!({}),
        json!({"keys":[]}),
        json!({"keys":[{"kty":"EC"}]}),
        json!({"keys":[{"kty":"RSA","alg":"none"}]}),
        json!({"keys":[{"kty":"RSA","use":"enc"}]}),
    ] {
        assert!(SigningKeys::from_trusted_json(document.to_string().as_bytes(), 1000).is_err());
    }
    for field in ["kid", "n", "e"] {
        let mut document = jwks();
        document["keys"][0][field] = json!(if field == "kid" { "" } else { "%" });
        assert!(SigningKeys::from_trusted_json(document.to_string().as_bytes(), 1000).is_err());
    }
    assert!(SigningKeys::from_trusted_json(&vec![b' '; 2 * 1024 * 1024 + 1], 1000).is_err());
    assert!(SigningKeys::from_trusted_json(b"bad", 1000).is_err());
    assert!(
        Teams::new(
            "i",
            "app",
            "tenant",
            "http://untrusted.invalid",
            "token",
            keys()
        )
        .is_err()
    );
}
#[tokio::test]
async fn loopback_connector_reply_cards_edits_reactions_typing_and_delete() {
    let server = Server::start(vec![
        (200, json!({"id":"out"})),
        (200, json!({"id":"reply"})),
        (200, json!({})),
        (204, Value::Null),
        (204, Value::Null),
        (200, json!({})),
        (200, json!({})),
    ])
    .await;
    let adapter = adapter(&server.origin);
    let source = match adapter
        .receive(&signed(body(&server.origin), &server.origin))
        .unwrap()
        .events
        .remove(0)
        .kind
    {
        EventKind::Message(message) => message,
        _ => panic!(),
    };
    let receipt = adapter
        .post(
            &key(),
            Content::Card(Card {
                title: "Approve".into(),
                body: "Continue?".into(),
                actions: vec![Button::new("approve", "Approve")],
            }),
        )
        .await
        .unwrap();
    adapter
        .reply(&source, Content::Markdown("reply".into()))
        .await
        .unwrap();
    adapter
        .edit(&receipt.messages[0], Content::Text("edit".into()))
        .await
        .unwrap();
    adapter
        .react(&receipt.messages[0], Some("👍"))
        .await
        .unwrap();
    adapter
        .remove_reaction(&receipt.messages[0], "👍")
        .await
        .unwrap();
    adapter.typing(&receipt.messages[0]).await.unwrap();
    adapter.delete(&receipt.messages[0]).await.unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 7);
    assert_eq!(
        requests[0].path,
        "/v3/conversations/conversation/activities"
    );
    assert_eq!(
        requests[1].path,
        "/v3/conversations/conversation/activities/message"
    );
    assert_eq!(
        requests[3].path,
        "/v3/conversations/conversation/activities/out/reactions/like"
    );
    let card: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(
        card["attachments"][0]["content"]["actions"][0]["data"]["action_id"],
        "approve"
    );
}
struct KeyTransport {
    status: u16,
}
#[async_trait]
impl Transport for KeyTransport {
    async fn execute(&self, request: Request) -> Result<Response> {
        assert_eq!(
            request.url,
            "https://login.botframework.com/v1/.well-known/keys"
        );
        assert!(request.headers.is_empty());
        Ok(Response {
            status: self.status,
            headers: Default::default(),
            body: jwks().to_string().into_bytes(),
        })
    }
}
#[tokio::test]
async fn pinned_jwks_loading_invalid_scope_and_unknown_delivery() {
    assert!(
        SigningKeys::fetch(Arc::new(KeyTransport { status: 200 }))
            .await
            .is_ok()
    );
    assert!(
        SigningKeys::fetch(Arc::new(KeyTransport { status: 503 }))
            .await
            .is_err()
    );
    let server = Server::start(vec![(503, json!({})), (200, json!({}))]).await;
    let adapter = adapter(&server.origin);
    for _ in 0..2 {
        assert!(matches!(
            adapter.post(&key(), Content::Text("x".into())).await,
            Err(Error::DeliveryUnknown)
        ));
    }
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    let target = MessageRef {
        conversation: key(),
        id: "out".into(),
    };
    assert!(adapter.react(&target, None).await.is_err());
    assert!(adapter.remove_reaction(&target, "").await.is_err());
    assert!(
        adapter
            .post(
                &ConversationKey {
                    thread: Some("bad".into()),
                    ..key()
                },
                Content::Text("x".into())
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn signed_activity_through_coordinator_preserves_native_reply_context() {
    let server = Server::start(vec![(200, json!({"id":"out"}))]).await;
    let channels = Channels::builder()
        .adapter(adapter(&server.origin))
        .on_direct_message(|ctx| async move {
            ctx.thread().post("Agent reply.").await?;
            Ok(())
        })
        .build()
        .unwrap();
    let ingress = channels
        .receive(
            Provider::Teams,
            "install",
            &signed(body(&server.origin), &server.origin),
        )
        .unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 0);
    for event in ingress.events {
        assert!(channels.dispatch(event).await.unwrap());
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].path,
        "/v3/conversations/conversation/activities/message"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap()["text"],
        "Agent reply."
    );
}

#[test]
fn signing_key_bound_accepts_the_current_microsoft_keyset_shape() {
    // Microsoft's public endpoint returned 263 keys on 2026-10-28 (93 Teams endorsed).
    // Runtime-generated public material keeps this test offline and rotation-independent.
    let key = jwks()["keys"][0].clone();
    let rows = (0..263)
        .map(|i| {
            let mut key = key.clone();
            key["kid"] = json!(format!("key-{i}"));
            key
        })
        .collect::<Vec<_>>();
    assert!(
        SigningKeys::from_trusted_json(json!({"keys":rows}).to_string().as_bytes(), 1000).is_ok()
    );
    assert!(
        SigningKeys::from_trusted_json(json!({"keys":vec![key;513]}).to_string().as_bytes(), 1000)
            .is_err()
    );
}

#[test]
fn submitted_adaptive_card_matches_form_snapshot() {
    let service = "https://smba.trafficmanager.net/teams";
    let teams = adapter(service);
    let ui = Ui::builder()
        .form(
            "schedule",
            "Schedule",
            [UiInput {
                id: "day".into(),
                label: "Date".into(),
                kind: InputKind::Date,
                required: true,
            }],
        )
        .build()
        .unwrap();
    teams
        .plan_ui(&ui)
        .unwrap()
        .check(UiPolicy::RequireNative)
        .unwrap();
    let mut message = body(service);
    message["replyToId"] = json!("original");
    message["value"] = json!({"action_id":"schedule","ck_kind":"form","day":"2028-02-29"});
    let ingress = teams.receive(&signed(message, service)).unwrap();
    let EventKind::Action(action) = &ingress.events[0].kind else {
        panic!()
    };
    assert!(
        matches!(ui.submission(action),Ok(UiSubmission::Form{id,values}) if id=="schedule"&&values["day"]=="2028-02-29")
    );
}
