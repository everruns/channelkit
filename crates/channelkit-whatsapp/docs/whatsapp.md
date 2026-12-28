# WhatsApp Business Cloud API integration

Receive signed webhooks, reply during the customer-service window and send approved templates to opted-in recipients.

## Send an approved template

Use a test recipient and replace the example template with one approved for your business. Add `serde_json = "1"` under `[dependencies]` for the components array.

```rust,no_run
use channelkit::{ConversationKey, Provider};
use channelkit_whatsapp::WhatsApp;

pub async fn example() -> channelkit::Result<()> {
    let whatsapp = WhatsApp::from_env("business-installation")?;
    let target = ConversationKey::new(
        Provider::Whatsapp,
        "business-installation",
        "15550000001",
        None,
    )?;
    let receipt = whatsapp
        .send_template(
            &target,
            "approved_template",
            "en_US",
            serde_json::json!([]),
        )
        .await?;
    assert!(!receipt.messages.is_empty());
    Ok(())
}
```

| Environment variable | Purpose |
| --- | --- |
| `WHATSAPP_ACCESS_TOKEN` | Authorize Cloud API calls |
| `WHATSAPP_PHONE_NUMBER_ID` | Select the business number |
| `WHATSAPP_VERIFY_TOKEN` | Answer the GET challenge |
| `WHATSAPP_APP_SECRET` | Verify signed POST requests |

The default Graph API version is pinned to v25.0;
`api_origin` is available for version upgrades, testing, and host-controlled transport.

## Setup and verification

Provision a Meta business account/number and token with the required messaging access.
Configure your application's public HTTPS webhook endpoint and subscribe the business
account to messages. A test number requires an approved test recipient. An approved
template and language are necessary for a proactive outside-window send.

GET verification checks the configured verification token and returns `hub.challenge`.
Signed POSTs use the app secret and `X-Hub-Signature-256` over raw bytes. These two
credentials serve different purposes. The adapter checks the phone-number ID and
processes all matching entries/changes/messages/statuses in the batch. Unsupported
message types do not become user prompts.

## Messages, actions, and identities

Text and media references become Message values. Interactive buttons, lists, and
quick replies become Action events; reactions become Set/clear changes. A reaction
clear may not report the previous emoji. Do not invent a removed value or a count.
Delivery statuses are separate events and do not invoke an agent message handler.

Phone-based and business-scoped sender IDs are accepted. When both arrive, the phone
identity is selected; ID-only senders use the business-scoped identity. Identity-change
system events are exposed to the host. Canonical alias retention/rotation and restart
continuity are host responsibilities; this library has no persistent identity table.

### Choose a reply or template

`ctx.thread().post()` quotes the source message for a contextual WhatsApp reply and
checks the observed timestamp. `WhatsApp::reply` offers the same operation directly.
Use a host-trusted timestamp for delayed window checks. Free-form sends can be rejected
by Meta after the customer-service window closes. Never silently replace text with a
template; call `send_template` explicitly with an approved name, language, and components.

## Native limits and output

| Content | Limit |
| --- | --- |
| Text | Split at 4,096 Unicode scalar values |
| Reply buttons | 3 per card, 20 characters per label |
| Card | 60-character header and 1,024-character body |
| `send_list` | 10 choices |

Oversized card and list fields return errors. The adapter never silently truncates them.

The library exposes image/audio/video/document/sticker media, bounded upload/download,
read receipt, and typing operations. Typing also marks the source message read and is
an explicit application choice. Edit/delete/native history are Unsupported.

Streamed output is bounded and buffered, then sent when complete. There is no native
progressive edit. API acceptance returns a message reference; delivered/read/failed
status updates arrive later. A template accepted response does not prove handset receipt.
This snapshot does not implement commerce, Flows, calls, or persistent conversation history.

## Common failures

A verified webhook without events usually means the subscribed business number or
phone-number ID does not match. A 401 means app-secret/signature failure. Provider token,
permission, or business-account issues return typed Rejected codes. Closed reply windows
return ReplyWindowClosed. Missing live credentials fail preflight; they never skip tests.

## Test locally

```sh
cargo test -p channelkit-whatsapp
```

## References

[WhatsApp Cloud API](https://developers.facebook.com/docs/whatsapp/cloud-api/)
and [Meta's official typing/read API](https://www.postman.com/meta/whatsapp-business-platform/request/lhf0duq/send-typing-indicator-and-read-receipt).

## Generated UI in the source tree

Rich UI supports three reply buttons or a single-select list of up to ten rows within the interactive body limit. The selected row ID maps back through `Ui::submission`. Multiple selects, forms, confirmations and independent button values are unsupported.
