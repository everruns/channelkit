use channelkit::{Adapter, Control, Error, EventKind, MAX_WEBHOOK_BYTES, WebhookRequest};
use channelkit_slack::{Clock, Slack};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> u64 {
        1000
    }
}
fn slack() -> Slack {
    Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
        .unwrap()
        .clock(Arc::new(FixedClock))
}
fn signed(value: &Value) -> WebhookRequest {
    let body = value.to_string().into_bytes();
    let mut mac = Hmac::<Sha256>::new_from_slice(b"synthetic-secret").unwrap();
    mac.update(b"v0:1000:");
    mac.update(&body);
    WebhookRequest::post(body)
        .header("x-slack-request-timestamp", "1000")
        .header(
            "x-slack-signature",
            format!("v0={}", hex::encode(mac.finalize().into_bytes())),
        )
}
fn callback(event: Value) -> Value {
    json!({"type":"event_callback","team_id":"T1","event_id":"E1","event":event})
}
fn socket(payload: Value) -> Vec<u8> {
    json!({"type":"events_api","envelope_id":"envelope-1","payload":payload})
        .to_string()
        .into_bytes()
}

#[test]
fn signed_http_and_authenticated_socket_share_normalization() {
    let payload = callback(
        json!({"type":"app_mention","channel":"C1","channel_type":"channel","user":"U1","ts":"1000.001","text":"hello","subtype":"thread_broadcast","files":[{"id":"F1","name":"report.pdf","mimetype":"application/pdf","size":30,"url_private":"never-retain-this","is_external":false}],"attachments":[{"title":"Report","text":"Summary","image_url":"https://images.example/test.png"}]}),
    );
    let http = slack().receive_with_context(&signed(&payload)).unwrap();
    let ws = slack().receive_socket_mode(&socket(payload)).unwrap();
    assert_eq!(http.ingress.events, ws.ingress.events);
    assert_eq!(http.context, ws.context);
    assert_eq!(ws.envelope_id.as_deref(), Some("envelope-1"));
    assert!(http.envelope_id.is_none());
    assert_eq!(http.context.channel_type.as_deref(), Some("channel"));
    assert_eq!(http.context.subtype.as_deref(), Some("thread_broadcast"));
    assert_eq!(http.context.files[0].name.as_deref(), Some("report.pdf"));
    assert_eq!(http.context.attachments[0].title.as_deref(), Some("Report"));
    let saved = serde_json::to_string(&http.context).unwrap();
    assert!(!saved.contains("never-retain-this"));
    assert_eq!(
        serde_json::from_str::<channelkit_slack::SlackEventContext>(&saved).unwrap(),
        http.context
    );
}

#[test]
fn socket_scope_and_bounds_are_checked_and_http_cannot_choose_trusted_path() {
    let payload =
        callback(json!({"type":"message","channel":"C1","user":"U1","ts":"1","text":"hello"}));
    let body = socket(payload.clone());
    assert!(matches!(
        slack().receive(&WebhookRequest::post(body)),
        Err(Error::Authentication)
    ));
    for value in [
        json!({"type":"events_api","envelope_id":"E","payload":{"type":"url_verification","challenge":"x"}}),
        json!({"type":"events_api","envelope_id":"E","payload":{"type":"event_callback","team_id":"T2","event":{}}}),
        json!({"type":"events_api","envelope_id":"E","payload":{"type":"event_callback","event":{}}}),
        json!({"type":"events_api","payload":payload}),
        json!({"type":"hello","envelope_id":"E","payload":{}}),
    ] {
        assert!(
            slack()
                .receive_socket_mode(value.to_string().as_bytes())
                .is_err()
        );
    }
    assert!(slack().receive_socket_mode(b"not-json").is_err());
    assert!(matches!(
        slack().receive_socket_mode(&vec![b' '; MAX_WEBHOOK_BYTES + 1]),
        Err(Error::Capacity(_))
    ));
    let mut changed = signed(&payload);
    changed.body.push(b' ');
    assert!(matches!(
        slack().receive_with_context(&changed),
        Err(Error::Authentication)
    ));
}

#[test]
fn ephemeral_actions_keep_container_reference_without_persisting_response_url() {
    let payload = json!({"type":"block_actions","team":{"id":"T1"},"user":{"id":"U1"},"container":{"channel_id":"C1","message_ts":"1000.002","thread_ts":"1000.001","is_ephemeral":true},"response_url":"https://hooks.slack.com/actions/T1/123/secret","actions":[{"action_id":"approve","action_ts":"1000.003","value":"host-owned-binding"}]});
    let parsed = slack().receive_with_context(&signed(&payload)).unwrap();
    let EventKind::Action(action) = &parsed.ingress.events[0].kind else {
        panic!("action expected")
    };
    assert_eq!(action.conversation.channel, "C1");
    assert_eq!(action.conversation.thread.as_deref(), Some("1000.001"));
    assert_eq!(action.message_id.as_deref(), Some("1000.002"));
    assert_eq!(action.value, "host-owned-binding");
    assert!(parsed.context.interaction.as_ref().unwrap().is_ephemeral);
    assert!(
        !serde_json::to_string(&parsed.context)
            .unwrap()
            .contains("secret")
    );
    let ws = json!({"type":"interactive","envelope_id":"E","payload":payload});
    assert_eq!(
        slack()
            .receive_socket_mode(ws.to_string().as_bytes())
            .unwrap()
            .ingress
            .events,
        parsed.ingress.events
    );
}

#[test]
fn legacy_only_and_external_files_are_not_lost() {
    for event in [
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","attachments":[{"title":"Canvas","text":"Notes","fallback":"Read notes"}]}),
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","files":[{"is_external":true,"name":"Drive document","permalink":"https://example.com/doc"}]}),
    ] {
        let result = slack()
            .receive_with_context(&signed(&callback(event)))
            .unwrap();
        assert_eq!(result.ingress.events.len(), 1);
        assert!(!result.context.files.is_empty() || !result.context.attachments.is_empty());
    }
    let empty = callback(
        json!({"type":"message","channel":"C1","user":"U1","ts":"1","attachments":[{}],"files":[{}]}),
    );
    assert!(
        slack()
            .receive_with_context(&signed(&empty))
            .unwrap()
            .ingress
            .events
            .is_empty()
    );
}

#[test]
fn control_aliases_preserve_nested_actor_and_thread() {
    let payload = callback(
        json!({"type":"assistant_thread_context_changed","assistant_thread":{"channel_id":"D1","thread_ts":"1","user_id":"U1","context":{"channel_id":"C2"}}}),
    );
    let parsed = slack().receive_socket_mode(&socket(payload)).unwrap();
    assert!(
        matches!(&parsed.ingress.events[0].kind,EventKind::Control{actor:Some(actor),action:Control::View(view),..} if actor.id=="U1" && view["channel_id"]=="C2")
    );
}

#[test]
fn semantic_message_ids_include_channel_but_fold_mention_duplicates() {
    let parse = |kind: &str, channel: &str| {
        slack()
            .receive(&signed(&callback(
                json!({"type":kind,"channel":channel,"user":"U1","ts":"1","text":"hello"}),
            )))
            .unwrap()
            .events[0]
            .id
            .clone()
    };
    assert_eq!(parse("message", "C1"), parse("app_mention", "C1"));
    assert_ne!(parse("message", "C1"), parse("message", "C2"));
}

#[test]
fn socket_only_installations_require_no_http_secret_and_cannot_verify_http() {
    let slack = Slack::new_socket_mode("install", "T1", "synthetic-token").unwrap();
    let payload =
        callback(json!({"type":"message","channel":"C1","user":"U1","ts":"1","text":"hello"}));
    assert_eq!(
        slack
            .receive_socket_mode(&socket(payload.clone()))
            .unwrap()
            .ingress
            .events
            .len(),
        1
    );
    assert!(matches!(
        slack.receive(&signed(&payload)),
        Err(Error::Unsupported("Slack signed HTTP ingress"))
    ));
    assert!(matches!(
        slack.receive_with_context(&signed(&payload)),
        Err(Error::Unsupported("Slack signed HTTP ingress"))
    ));
    for (installation, team, token) in [
        ("", "T1", "token"),
        ("install", "", "token"),
        ("install", "T1", ""),
    ] {
        assert!(Slack::new_socket_mode(installation, team, token).is_err());
    }
}
