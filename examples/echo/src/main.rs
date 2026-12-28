use channelkit::{
    http::{Request, Response, Transport},
    *,
};
use channelkit_slack::{
    Slack, SlackButton, SlackCard, SlackMessageMetadata, SlackPostOptions, SlackUploadOptions,
};
use channelkit_whatsapp::WhatsApp;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

struct Transcript {
    calls: Arc<Mutex<Vec<Value>>>,
}

struct LiveMediaTransport(channelkit::http::ReqwestTransport);
#[async_trait]
impl Transport for LiveMediaTransport {
    async fn execute(&self, request: Request) -> Result<Response> {
        let media = request.url.starts_with("https://files.slack.com/")
            || request.url.starts_with("https://files-pri.slack.com/");
        let metadata = request.url.starts_with("https://slack.com/api/files.info?");
        let completion = request.url == "https://slack.com/api/files.completeUploadExternal";
        let requested_file = completion
            .then(|| serde_json::from_slice::<Value>(&request.body).ok())
            .flatten()
            .and_then(|value| value["files"][0]["id"].as_str().map(str::to_owned));
        let response = self.0.execute(request).await?;
        if media && (300..400).contains(&response.status) {
            let location = response
                .headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("location"))
                .map(|(_, value)| value.as_str());
            let (host, route) = location
                .map(media_location_class)
                .unwrap_or(("absent", "absent"));
            println!(
                "Live Slack media redirect: status {}, host {host}, route {route}",
                response.status
            );
        }
        if metadata && let Ok(value) = response.json() {
            let file = &value["file"];
            let private = file["url_private"].as_str().map(media_location_class);
            let download = file["url_private_download"]
                .as_str()
                .map(media_location_class);
            println!(
                "Live Slack media metadata: private {:?}, download {:?}",
                private, download
            );
            let files_read = response
                .headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("x-oauth-scopes"))
                .map(|(_, value)| value.split(',').any(|scope| scope.trim() == "files:read"));
            println!("Live Slack media metadata scope: files:read {files_read:?}");
        }
        if completion && let Ok(value) = response.json() {
            let count = value["files"].as_array().map_or(0, Vec::len);
            let matches = requested_file
                .as_deref()
                .is_some_and(|id| value["files"][0]["id"].as_str() == Some(id));
            println!(
                "Live Slack upload completion: files {count}, requested ID confirmed {matches}"
            );
        }
        Ok(response)
    }
}

// Output is a closed set of static labels, never a URL, workspace label, path or query.
fn media_location_class(value: &str) -> (&'static str, &'static str) {
    let Ok(url) = url::Url::parse(value) else {
        return ("invalid-or-relative", "unclassified");
    };
    let host = match url.host_str() {
        Some("files.slack.com") => "files.slack.com",
        Some("files-pri.slack.com") => "files-pri.slack.com",
        Some("slack.com") => "slack.com",
        Some(host) if host.ends_with(".slack.com") => "workspace.slack.com",
        Some(host) if host == "slack-edge.com" || host.ends_with(".slack-edge.com") => {
            "slack-edge.com"
        }
        Some(host) if host == "slack-files.com" || host.ends_with(".slack-files.com") => {
            "slack-files.com"
        }
        Some(host) if host.ends_with(".cloudfront.net") => "cloudfront.net",
        Some(host) if host.ends_with(".amazonaws.com") => "amazonaws.com",
        _ => "unapproved",
    };
    let route = if url.path().starts_with("/signin") {
        "signin"
    } else if url.path().starts_with("/auth") {
        "auth"
    } else if url.path().contains("/download/") {
        "download"
    } else {
        "other"
    };
    (host, route)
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
async fn echo(ctx: MessageContext) -> Result<()> {
    ctx.thread()
        .post(format!("echo: {}", ctx.message().text))
        .await?;
    Ok(())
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
    let channels = Channels::builder()
        .adapter(slack)
        .adapter(whatsapp)
        .on_new_mention(|ctx| async move {
            ctx.thread().subscribe().await?;
            echo(ctx).await
        })
        .on_subscribed_message(echo)
        .on_direct_message(echo)
        .build()?;

    let mention = message(Provider::Slack, "slack-example", "C-example");
    let mut follow_up = mention.clone();
    follow_up.id = "input2".into();
    if let EventKind::Message(reply) = &mut follow_up.kind {
        reply.mentioned = false;
        reply.reference.id = "2.000".into();
        reply.text = "still there?".into();
    }
    let direct = message(Provider::Whatsapp, "whatsapp-example", "15550000001");
    for event in [mention, follow_up, direct] {
        assert!(channels.dispatch(event.clone()).await?);
        // Successful dispatches are remembered in bounded memory for this process.
        assert!(!channels.dispatch(event).await?);
    }
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0]["thread_ts"], "1.000");
    assert_eq!(calls[1]["thread_ts"], calls[0]["thread_ts"]);
    assert_eq!(calls[2]["context"]["message_id"], "1.000");
    assert_eq!(calls[0]["text"], "echo: hello");
    assert_eq!(calls[1]["text"], "echo: still there?");
    assert_eq!(calls[2]["text"]["body"], calls[0]["text"]);
    println!(
        "Slack mention → thread {} → {}",
        calls[0]["thread_ts"], calls[0]["text"]
    );
    println!(
        "Slack follow-up without a mention → same thread → {}",
        calls[1]["text"]
    );
    println!(
        "WhatsApp DM → reply to {} → {}",
        calls[2]["context"]["message_id"], calls[2]["text"]["body"]
    );
    println!("Six dispatches, three simulated sends. All duplicates were ignored.");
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
    let transport: channelkit::http::SharedTransport = Arc::new(LiveMediaTransport(
        channelkit::http::ReqwestTransport::new()?,
    ));
    let token =
        std::env::var("SLACK_BOT_TOKEN").map_err(|_| Error::InvalidInput("SLACK_BOT_TOKEN"))?;
    let channel = std::env::var("SLACK_TEST_CHANNEL")
        .map_err(|_| Error::InvalidInput("SLACK_TEST_CHANNEL"))?;
    let auth = live_slack_step(
        "authentication",
        channelkit_slack::inspect_token(&token, "https://slack.com/api", transport.clone()),
    )
    .await?;
    let expected =
        std::env::var("SLACK_TEAM_ID").map_err(|_| Error::InvalidInput("SLACK_TEAM_ID"))?;
    if auth.team_id != expected {
        return Err(Error::Scope);
    }
    let secret = std::env::var("SLACK_SIGNING_SECRET")
        .map_err(|_| Error::InvalidInput("SLACK_SIGNING_SECRET"))?;
    let bot_user = auth.user_id;
    let slack = Slack::new("live-slack", auth.team_id, token, secret)?
        .transport(transport)
        .bot_user(bot_user.clone());
    let user = live_slack_step("native user lookup", slack.lookup_user(&bot_user)).await?;
    if user.id != bot_user || !user.is_bot {
        return Err(Error::InvalidResponse);
    }
    let target = ConversationKey::new(Provider::Slack, "live-slack", channel, None)?;
    let receipt=live_slack_step("message API acceptance",slack.post(&target,Content::Markdown("**Channelkit live integration**\nRust adapter → Slack API → readback → reaction → cleanup.".into()))).await?;
    let reference = &receipt.messages[0];
    let check=async{
        let mut thread = target.clone();
        thread.thread = Some(reference.id.clone());
        let page = live_slack_step("native thread history API", slack.history_with_context(&thread, None, 1)).await?;
        if !page.messages.iter().any(|entry| entry.message.reference.id == reference.id) {
            return Err(Error::InvalidResponse);
        }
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
        let replacement = "Channelkit plain replacement fixture";
        live_slack_step("plain replacement", slack.edit(reference, Content::Text(replacement.into()))).await?;
        let result = live_slack_step("plain replacement readback", slack.api_call("conversations.history", json!({"channel":target.channel,"oldest":reference.id,"latest":reference.id,"inclusive":true,"limit":1}), false)).await?;
        if !result["messages"].as_array().into_iter().flatten().any(|message| message["ts"] == reference.id && plain_replacement_readback(message, replacement)) { return Err(Error::InvalidResponse); }
        if reactions {
            live_slack_cards(&slack, &target).await?;
            live_slack_ui(&slack, &target).await?;
            let bytes = b"Synthetic Channelkit integration fixture\n";
            let filename=format!("channelkit-live-{}-{}.txt",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|Error::InvalidInput("system clock"))?.as_nanos());
            let file_id = live_slack_step("file upload",async { slack.upload_with_options(&target, &filename, bytes, &SlackUploadOptions { initial_comment: Some("Synthetic Channelkit file fixture".into()), ..Default::default() }).await.map(|file| file.id) }).await?;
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
        match slack.download(attachment, 25 * 1024 * 1024).await {
            Err(error)
                if reads < 8
                    && (matches!(error, Error::InvalidResponse)
                        || matches!(&error, Error::Rejected { code } if matches!(code.as_str(), "file_deleted" | "file_not_found"))) =>
            {
                println!(
                    "Live Slack newly-uploaded file read unavailable, read {reads}/8; retrying GET only"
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
/// Every rich block must be accepted natively: a Markdown fallback fails the gate.
async fn live_slack_ui(slack: &Slack, target: &ConversationKey) -> Result<()> {
    use channelkit::{Align, Ui, UiBlock, UiButton, UiColumn, UiField, UiTable};
    let ui = Ui::new(vec![
        UiBlock::Heading("Channelkit synthetic report".into()),
        UiBlock::Context("Synthetic API test; no operation is authorized by this message.".into()),
        UiBlock::Fields(vec![
            UiField {
                label: "Shipped".into(),
                value: "2".into(),
            },
            UiField {
                label: "Cost".into(),
                value: "**$0.35**".into(),
            },
        ]),
        UiBlock::Divider,
        UiBlock::Table(UiTable {
            columns: vec![
                UiColumn {
                    title: "Item".into(),
                    align: Align::Left,
                },
                UiColumn {
                    title: "Cost".into(),
                    align: Align::Right,
                },
            ],
            rows: vec![
                vec![
                    "[Example](https://example.com/) `code`".into(),
                    "$0.08".into(),
                ],
                vec!["**Plain** row".into()],
            ],
        }),
        UiBlock::Text("**Markdown** paragraph with a [link](https://example.com/).".into()),
        UiBlock::Actions(vec![
            UiButton {
                id: "synthetic_ui_choice".into(),
                label: "Synthetic choice".into(),
                value: Some("synthetic".into()),
                url: None,
                primary: true,
                confirm: Some("Synthetic confirmation text".into()),
            },
            UiButton {
                id: "synthetic_ui_link".into(),
                label: "Example link".into(),
                value: None,
                url: Some("https://example.com/".into()),
                primary: false,
                confirm: None,
            },
        ]),
    ])?;
    let receipt = live_slack_step(
        "native rich message acceptance",
        slack.post_ui(target, &ui, &SlackPostOptions::default(), None),
    )
    .await?;
    let reference = &receipt.messages[0];
    let read = || {
        slack.api_call("conversations.history", json!({"channel":target.channel,"oldest":reference.id,"latest":reference.id,"inclusive":true,"limit":1}), false)
    };
    let check = async {
        let history = live_slack_step("native rich message readback", read()).await?;
        let message = history["messages"]
            .as_array()
            .and_then(|m| m.iter().find(|m| m["ts"] == reference.id))
            .ok_or(Error::InvalidResponse)?;
        let kinds = message["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b["type"].as_str())
            .collect::<Vec<_>>();
        println!("Live Slack rich blocks: {kinds:?}");
        if ![
            "header", "context", "section", "divider", "table", "actions",
        ]
        .iter()
        .all(|k| kinds.contains(k))
        {
            return Err(Error::InvalidResponse);
        }
        live_slack_step(
            "rich message settle",
            slack.settle_actions(reference, "Synthetic choice recorded"),
        )
        .await?;
        let history = live_slack_step("settled readback", read()).await?;
        let settled = history["messages"]
            .as_array()
            .and_then(|m| m.iter().find(|m| m["ts"] == reference.id))
            .ok_or(Error::InvalidResponse)?;
        if settled["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|b| b["type"] == "actions")
        {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }
    .await;
    let cleanup = live_slack_step("rich message cleanup", slack.delete(reference)).await;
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

fn plain_replacement_readback(message: &Value, expected: &str) -> bool {
    if message["text"] != expected {
        return false;
    }
    let Some(blocks) = message.get("blocks") else {
        return true;
    };
    let Some(blocks) = blocks.as_array() else {
        return false;
    };
    if blocks.is_empty() {
        return true;
    }
    let [block] = blocks.as_slice() else {
        return false;
    };
    if block["type"] != "rich_text" {
        return false;
    }
    let Some(sections) = block["elements"].as_array() else {
        return false;
    };
    let [section] = sections.as_slice() else {
        return false;
    };
    if section["type"] != "rich_text_section" {
        return false;
    }
    let Some(elements) = section["elements"].as_array() else {
        return false;
    };
    let [element] = elements.as_slice() else {
        return false;
    };
    element["type"] == "text"
        && element["text"] == expected
        && element
            .get("style")
            .is_none_or(|style| style.as_object().is_some_and(serde_json::Map::is_empty))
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
    fn media_diagnostics_never_output_dynamic_url_components() {
        assert_eq!(
            media_location_class("https://private-workspace.slack.com/signin/secret?token=secret"),
            ("workspace.slack.com", "signin")
        );
        assert_eq!(
            media_location_class("https://secret.cloudfront.net/private?secret=secret"),
            ("cloudfront.net", "other")
        );
        assert_eq!(
            media_location_class("https://secret@evil.invalid/private?token=secret"),
            ("unapproved", "other")
        );
        assert_eq!(
            media_location_class("not-a-url"),
            ("invalid-or-relative", "unclassified")
        );
    }
    #[test]
    fn readback_checks_semantics_after_slack_translation() {
        let plain = json!({"text":"safe","blocks":[{"type":"rich_text","elements":[{"type":"rich_text_section","elements":[{"type":"text","text":"safe"}]}]}]});
        assert!(plain_replacement_readback(&plain, "safe"));
        let mut stale = plain.clone();
        stale["blocks"][0]["elements"][0]["elements"][0]["text"] = json!("stale");
        assert!(!plain_replacement_readback(&stale, "safe"));
        let mut extra = plain.clone();
        extra["blocks"][0]["elements"][0]["elements"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"text","text":"stale"}));
        assert!(!plain_replacement_readback(&extra, "safe"));
        let mut styled = plain.clone();
        styled["blocks"][0]["elements"][0]["elements"][0]["style"] = json!({"bold":true});
        assert!(!plain_replacement_readback(&styled, "safe"));
        assert!(plain_replacement_readback(&json!({"text":"safe"}), "safe"));
        assert!(plain_replacement_readback(
            &json!({"text":"safe","blocks":[]}),
            "safe"
        ));
        assert!(!plain_replacement_readback(
            &json!({"text":"safe","blocks":[{"text":"stale"}]}),
            "safe"
        ));
        assert!(!plain_replacement_readback(
            &json!({"text":"safe","blocks":null}),
            "safe"
        ));
        assert!(!plain_replacement_readback(
            &json!({"text":"stale"}),
            "safe"
        ));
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
        malformed: bool,
    }
    #[async_trait]
    impl Transport for FileReads {
        async fn execute(&self, request: Request) -> Result<Response> {
            assert_eq!(
                request.method, "GET",
                "readiness polling must never send or complete an upload"
            );
            let count = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let body = if self.malformed && (count == 0 || self.permanent.is_some()) {
                b"not JSON".to_vec()
            } else if let Some(error) = self.permanent {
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
        for malformed in [false, true] {
            let transport = Arc::new(FileReads {
                calls: std::sync::atomic::AtomicUsize::new(0),
                permanent: None,
                malformed,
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
    }
    #[tokio::test]
    async fn new_upload_malformed_read_budget_is_bounded() {
        let transport = Arc::new(FileReads {
            calls: std::sync::atomic::AtomicUsize::new(0),
            permanent: Some("malformed"),
            malformed: true,
        });
        let slack = Slack::new("test", "T1", "synthetic-token", "synthetic-secret")
            .unwrap()
            .transport(transport.clone());
        assert!(matches!(
            new_upload_bytes(
                &slack,
                &Attachment {
                    id: "F1".into(),
                    name: None,
                    media_type: None,
                    size: None,
                }
            )
            .await,
            Err(Error::InvalidResponse)
        ));
        assert_eq!(transport.calls.load(std::sync::atomic::Ordering::SeqCst), 8);
    }
    #[tokio::test]
    async fn new_upload_visibility_budget_fails_closed_and_never_retries_permission_errors() {
        for (code, expected_reads) in [("file_deleted", 8), ("missing_scope", 1)] {
            let transport = Arc::new(FileReads {
                calls: std::sync::atomic::AtomicUsize::new(0),
                permanent: Some(code),
                malformed: false,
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
