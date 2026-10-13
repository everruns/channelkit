//! Bounded deterministic parser/property corpus; executed under scripts/probe.py.
use channelkit::*;
use channelkit_slack::{Clock, Slack};
use channelkit_whatsapp::WhatsApp;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;
struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> u64 {
        1000
    }
}
fn signed(bytes: Vec<u8>, slack: bool) -> WebhookRequest {
    let mut mac = Hmac::<Sha256>::new_from_slice(b"fixture-secret").unwrap();
    if slack {
        mac.update(b"v0:1000:");
    }
    mac.update(&bytes);
    let digest = hex::encode(mac.finalize().into_bytes());
    let request = WebhookRequest::post(bytes);
    if slack {
        request
            .header("x-slack-request-timestamp", "1000")
            .header("x-slack-signature", format!("v0={digest}"))
    } else {
        request.header("x-hub-signature-256", format!("sha256={digest}"))
    }
}
fn main() -> Result<()> {
    let slack =
        Slack::new("fixture", "T1", "fixture-token", "fixture-secret")?.clock(Arc::new(Fixed));
    let whatsapp = WhatsApp::new("fixture", "P1", "fixture-token", "fixture-secret", "verify")?;
    let values: Vec<Value> = vec![
        Value::Null,
        json!(true),
        json!(0),
        json!("🙂"),
        json!([]),
        json!({}),
        json!({"id":"id","text":"hello"}),
        json!([{"unexpected":"shape"}]),
    ];
    let mut seed = 0x6a09_e667_f3bc_c909u64;
    let mut count = 0;
    for index in 0..2048 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let value = &values[index % values.len()];
        let bodies = [
            json!({"type":"event_callback","team_id":"T1","event_id":"E1","event":value}).to_string().into_bytes(),
            json!({"object":"whatsapp_business_account","entry":[{"changes":[{"field":"messages","value":{"metadata":{"phone_number_id":"P1"},"messages":[value],"statuses":[value]}}]}]}).to_string().into_bytes(),
            json!({"type":"event_callback","team_id":"T1","event_id":"E1","event":{"type":"message","subtype":"message_changed","channel":"C1","message":value}}).to_string().into_bytes(),
            (0..(seed as usize % 4096)).map(|byte| seed.rotate_left(byte as u32) as u8).collect(),
        ];
        for bytes in bodies {
            // Normal errors/no-ops are allowed; panics, oversized output or forged acceptance are not.
            for (provider, ingress) in [
                (Provider::Slack, slack.receive(&signed(bytes.clone(), true))),
                (Provider::Whatsapp, whatsapp.receive(&signed(bytes, false))),
            ] {
                if let Ok(ingress) = ingress {
                    assert!(ingress.response.body.len() <= MAX_WEBHOOK_BYTES);
                    for event in ingress.events {
                        assert_eq!(event.conversation().provider, provider);
                        event.conversation().validate()?;
                    }
                }
                count += 1;
            }
        }
        let text = (0..index % 128)
            .map(|i| ["a", "🙂", "α", "\n", "\u{301}", "\0"][i % 6])
            .collect::<String>();
        let bound = 1 + seed as usize % 33;
        let parts = split_text(&text, bound)?;
        assert!(parts.iter().all(|part| part.chars().count() <= bound));
        assert_eq!(parts.concat(), text);
        for provider in [Provider::Slack, Provider::Whatsapp] {
            let key = ConversationKey::new(
                provider,
                "tenant:α/one",
                "channel:🙂/two",
                Some("thread:three".into()),
            )?;
            let restored: ConversationKey =
                serde_json::from_slice(&serde_json::to_vec(&key).unwrap()).unwrap();
            assert_eq!(key, restored);
        }
    }
    println!("{count} bounded signed-input cases; 2048 Unicode splitting/structured-ID cases PASS");
    Ok(())
}
