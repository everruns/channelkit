use channelkit::{
    http::{Request, Response, Transport},
    *,
};
use channelkit_slack::{Slack, SlackButton, SlackCard, SlackMessageMetadata, SlackPostOptions};
use channelkit_whatsapp::WhatsApp;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

struct Transcript {
    calls: Arc<Mutex<Vec<Value>>>,
}
#[async_trait]
impl Transport for Transcript {
    async fn execute(&self, request: Request) -> Result<Response> {
        let payload: Value = serde_json::from_slice(&request.body)
            .map_err(|_| Error::InvalidInput("example JSON"))?;
        let mut calls = self.calls.lock().unwrap();
        calls.push(payload);
        let value = if request.url.contains("slack.com") {
            json!({"ok":true,"ts":format!("{}.000",calls.len())})
        } else {
            json!({"messages":[{"id":format!("reply{}",calls.len())}]})
        };
        Ok(Response {
            status: 200,
            headers: BTreeMap::new(),
            body: value.to_string().into_bytes(),
        })
    }
}
fn message(provider: Provider, installation: &str, channel: &str) -> Event {
    Event {
        id: "input1".into(),
        kind: EventKind::Message(Message {
            reference: MessageRef {
                conversation: ConversationKey::new(
                    provider,
                    installation,
                    channel,
                    if provider == Provider::Slack {
                        Some("1.000".into())
                    } else {
                        None
                    },
                )
                .unwrap(),
                id: "1.000".into(),
            },
            author: User {
                id: "test-user".into(),
                display_name: Some("Alice".into()),
                is_bot: false,
            },
            text: "hello".into(),
            attachments: vec![],
            direct: provider == Provider::Whatsapp,
            mentioned: provider == Provider::Slack,
            reply_to: None,
            timestamp: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            ),
        }),
    }
}
async fn offline() -> Result<()> {
    let calls = Arc::new(Mutex::new(vec![]));
    let transport: Arc<dyn Transport> = Arc::new(Transcript {
        calls: calls.clone(),
    });
    let slack = Slack::new("slack-example", "T-example", "synthetic", "synthetic")?
        .transport(transport.clone());
    let whatsapp = WhatsApp::new(
        "whatsapp-example",
        "P-example",
        "synthetic",
        "synthetic",
        "synthetic",
    )?
    .transport(transport);
    let channels = channels! {adapters:[slack,whatsapp],on_message:|ctx:MessageContext|async move{ctx.thread().subscribe().await?;ctx.thread().post(format!("echo: {}",ctx.message().text)).await?;Ok(())},}?;
    for (provider, installation, channel) in [
        (Provider::Slack, "slack-example", "C-example"),
        (Provider::Whatsapp, "whatsapp-example", "15550000001"),
    ] {
        channels
            .dispatch(message(provider, installation, channel))
            .await?;
        println!(
            "{}: echo dispatched and provider receipt confirmed",
            provider.as_str()
        );
    }
    assert_eq!(calls.lock().unwrap().len(), 2);
    Ok(())
}
async fn live_slack_step<T>(
    name: &str,
    operation: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    let result = operation.await;
    println!(
        "Live Slack {name}: {}",
        if result.is_ok() { "PASS" } else { "FAIL" }
    );
    result
}
async fn live_slack(reactions: bool) -> Result<()> {
    let slack = Slack::from_env("live-slack")?;
    let channel = std::env::var("SLACK_TEST_CHANNEL")
        .map_err(|_| Error::InvalidInput("SLACK_TEST_CHANNEL"))?;
    let auth = live_slack_step(
        "authentication",
        slack.api_call("auth.test", json!({}), false),
    )
    .await?;
    let expected =
        std::env::var("SLACK_TEAM_ID").map_err(|_| Error::InvalidInput("SLACK_TEAM_ID"))?;
    if auth["team_id"] != expected {
        return Err(Error::Scope);
    }
    let target = ConversationKey::new(Provider::Slack, "live-slack", channel, None)?;
    let receipt=live_slack_step("message API acceptance",slack.post(&target,Content::Markdown("**Channelkit live integration**\nRust adapter → Slack API → readback → reaction → cleanup.".into()))).await?;
    let reference = &receipt.messages[0];
    let check=async{
        if reactions { live_slack_step("reaction add",slack.react(reference,Some("eyes"))).await?; live_slack_step("reaction removal",slack.remove_reaction(reference,"eyes")).await?; }
        live_slack_step("message edit",slack.edit(reference,Content::Markdown("**Channelkit live integration passed**".into()))).await?;
        let history = live_slack_step("adapter history API", slack.history(&target, None, 15)).await?;
        if !history.messages.iter().any(|message| message.reference.id == reference.id) {
            return Err(Error::InvalidResponse);
        }
        let result=live_slack_step("history API",slack.api_call("conversations.history",json!({"channel":target.channel,"oldest":reference.id,"latest":reference.id,"inclusive":true,"limit":1}),false)).await?;
        let matches=result["messages"].as_array().into_iter().flatten().filter(|m|m["ts"]==reference.id).collect::<Vec<_>>();
        if matches.is_empty(){println!("Live Slack readback: no matching test message; result count {}",result["messages"].as_array().map_or(0,Vec::len));return Err(Error::InvalidResponse);}
        if !formatted_readback(matches[0]) { return Err(Error::InvalidResponse); }
        if reactions {
            live_slack_cards(&slack, &target).await?;
            let bytes = b"Synthetic Channelkit integration fixture\n";
            let filename=format!("channelkit-live-{}-{}.txt",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|Error::InvalidInput("system clock"))?.as_nanos());
            let file_id = live_slack_step("file upload",slack.upload(&target, &filename, bytes)).await?;
            let media_result = live_slack_step("file download",new_upload_bytes(&slack,&Attachment { id: file_id.clone(), name: None, media_type: None, size: Some(bytes.len() as u64) })).await;
            let file_cleanup = live_slack_step("file cleanup",slack.api_call("files.delete", json!({"file": file_id}), false)).await;
            if media_result? != bytes { return Err(Error::InvalidResponse); }
            file_cleanup?;
        }
        Ok(())
    }.await;
    let cleanup = live_slack_step("message cleanup", slack.delete(reference)).await;
    check?;
    cleanup?;
    println!(
        "Live Slack: auth, markdown post, readback, edit, and cleanup PASS; reactions and media tested: {reactions}"
    );
    Ok(())
}
// Only the host's known-new upload gets this bounded read-availability budget.
// Never repeat upload/completion or reinterpret auth/scope/unknown-send failures.
async fn new_upload_bytes(slack: &Slack, attachment: &Attachment) -> Result<Vec<u8>> {
    let mut reads = 0;
    loop {
        reads += 1;
        match slack.download(attachment, 1024).await {
            Err(Error::Rejected { code })
                if matches!(code.as_str(), "file_deleted" | "file_not_found") && reads < 8 =>
            {
                println!(
                    "Live Slack newly-uploaded file visibility: {code}, read {reads}/8; retrying GET only"
                );
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            result => return result,
        }
    }
}
async fn live_slack_cards(slack: &Slack, target: &ConversationKey) -> Result<()> {
    let card = SlackCard {
        title: Some("Channelkit synthetic card".into()),
        text: "Synthetic API test; no operation is authorized by this card.".into(),
        actions: vec![
            SlackButton {
                action_id: "synthetic_choice".into(),
                label: "Synthetic choice".into(),
                value: Some("synthetic-pending-key".into()),
                url: None,
            },
            SlackButton {
                action_id: "synthetic_link".into(),
                label: "Example link".into(),
                value: None,
                url: Some("https://example.com/".into()),
            },
        ],
    };
    let options = SlackPostOptions {
        metadata: Some(SlackMessageMetadata {
            event_type: "channelkit_live_card".into(),
            event_payload: BTreeMap::from([("correlation".into(), json!("synthetic-only"))]),
        }),
    };
    let receipt = live_slack_step(
        "native card acceptance",
        slack.post_card(target, &card, &options),
    )
    .await?;
    let reference = &receipt.messages[0];
    let check=async {
        let history=live_slack_step("native card readback",slack.api_call("conversations.history",json!({
            "channel":target.channel,"oldest":reference.id,"latest":reference.id,"inclusive":true,"limit":1,"include_all_metadata":true,
        }),false)).await?;
        let message=history["messages"].as_array().and_then(|messages|messages.iter().find(|message|message["ts"]==reference.id)).ok_or(Error::InvalidResponse)?;
        if message["blocks"][2]["elements"][0]["value"]!="synthetic-pending-key"
            || message["blocks"][2]["elements"][1]["url"]!="https://example.com/"
            || message["metadata"]["event_payload"]["correlation"]!="synthetic-only" {
            return Err(Error::InvalidResponse);
        }
        live_slack_step("native card edit",slack.edit_card(reference,&SlackCard {title:None,text:"Synthetic card test completed.".into(),actions:vec![]})).await?;
        Ok(())
    }.await;
    let cleanup = live_slack_step("native card cleanup", slack.delete(reference)).await;
    check?;
    cleanup?;
    Ok(())
}
async fn live_whatsapp() -> Result<()> {
    let whatsapp = WhatsApp::from_env("live-whatsapp")?;
    let recipient = std::env::var("WHATSAPP_TEST_RECIPIENT")
        .map_err(|_| Error::InvalidInput("WHATSAPP_TEST_RECIPIENT"))?;
    let template = std::env::var("WHATSAPP_TEST_TEMPLATE")
        .map_err(|_| Error::InvalidInput("WHATSAPP_TEST_TEMPLATE"))?;
    let language = std::env::var("WHATSAPP_TEMPLATE_LANGUAGE")
        .map_err(|_| Error::InvalidInput("WHATSAPP_TEMPLATE_LANGUAGE"))?;
    let target = ConversationKey::new(Provider::Whatsapp, "live-whatsapp", recipient, None)?;
    let receipt = whatsapp
        .send_template(&target, &template, &language, json!([]))
        .await?;
    assert_eq!(receipt.status, DeliveryStatus::Accepted);
    println!(
        "Live WhatsApp: approved template accepted; delivery/read and inbound webhook evidence must be collected by the host"
    );
    Ok(())
}
#[tokio::main]
async fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None | Some("--offline") => offline().await,
        Some("--live-slack") => live_slack(true).await,
        Some("--live-slack-messaging") => live_slack(false).await,
        Some("--live-whatsapp") => live_whatsapp().await,
        _ => Err(Error::InvalidInput(
            "expected --offline, --live-slack, or --live-whatsapp",
        )),
    }
}

fn formatted_readback(message: &Value) -> bool {
    message["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|block| {
            if block["type"] == "markdown" {
                return block["text"] == "**Channelkit live integration passed**";
            }
            block["type"] == "rich_text"
                && block["elements"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|section| {
                        section["type"] == "rich_text_section"
                            && section["elements"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .any(|element| {
                                    element["type"] == "text"
                                        && element["text"] == "Channelkit live integration passed"
                                        && element["style"]["bold"] == true
                                })
                    })
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readback_checks_semantics_after_slack_translation() {
        assert!(formatted_readback(
            &json!({"blocks":[{"type":"markdown","text":"**Channelkit live integration passed**"}]})
        ));
        assert!(formatted_readback(
            &json!({"blocks":[{"type":"rich_text","elements":[{"type":"rich_text_section","elements":[{"type":"text","text":"Channelkit live integration passed","style":{"bold":true}}]}]}]})
        ));
        assert!(!formatted_readback(
            &json!({"blocks":[{"type":"rich_text","elements":[{"type":"rich_text_section","elements":[{"type":"text","text":"Channelkit live integration passed"}]}]}]})
        ));
        assert!(!formatted_readback(
            &json!({"blocks":[{"type":"markdown","text":"wrong"}]})
        ));
    }

    struct FileReads {
        calls: std::sync::atomic::AtomicUsize,
        permanent: Option<&'static str>,
    }
    #[async_trait]
    impl Transport for FileReads {
        async fn execute(&self, request: Request) -> Result<Response> {
            assert_eq!(
                request.method, "GET",
                "readiness polling must never send or complete an upload"
            );
            let count = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let body = if let Some(error) = self.permanent {
                json!({"ok":false,"error":error}).to_string().into_bytes()
            } else if count == 0 {
                json!({"ok":false,"error":"file_deleted"})
                    .to_string()
                    .into_bytes()
            } else if request.url.contains("/files.info?") {
                json!({"ok":true,"file":{"url_private":"https://files.slack.com/file"}})
                    .to_string()
                    .into_bytes()
            } else {
                b"synthetic".to_vec()
            };
            Ok(Response {
                status: 200,
                headers: BTreeMap::new(),
                body,
            })
        }
    }
    #[tokio::test]
    async fn new_upload_visibility_can_settle_without_retrying_a_send() {
        let transport = Arc::new(FileReads {
            calls: std::sync::atomic::AtomicUsize::new(0),
            permanent: None,
        });
        let slack = Slack::new("test", "T1", "synthetic-token", "synthetic-secret")
            .unwrap()
            .transport(transport.clone());
        let bytes = new_upload_bytes(
            &slack,
            &Attachment {
                id: "F1".into(),
                name: None,
                media_type: None,
                size: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(bytes, b"synthetic");
        assert_eq!(transport.calls.load(std::sync::atomic::Ordering::SeqCst), 3);
    }
    #[tokio::test]
    async fn new_upload_visibility_budget_fails_closed_and_never_retries_permission_errors() {
        for (code, expected_reads) in [("file_deleted", 8), ("missing_scope", 1)] {
            let transport = Arc::new(FileReads {
                calls: std::sync::atomic::AtomicUsize::new(0),
                permanent: Some(code),
            });
            let slack = Slack::new("test", "T1", "synthetic-token", "synthetic-secret")
                .unwrap()
                .transport(transport.clone());
            assert!(
                matches!(new_upload_bytes(&slack,&Attachment{id:"F1".into(),name:None,media_type:None,size:None}).await,Err(Error::Rejected{code:actual}) if actual==code)
            );
            assert_eq!(
                transport.calls.load(std::sync::atomic::Ordering::SeqCst),
                expected_reads
            );
        }
    }
}
