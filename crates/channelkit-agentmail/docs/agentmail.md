# AgentMail email transport

Read an inbox, route messages by recipient, and reply in the original thread.
AgentMail uses typed email operations so you can keep the envelope, plain text
and HTML together. Use `AgentMail` directly, outside the chat `Adapter` interface.

## Connect an inbox

Add `channelkit` and `channelkit-agentmail` at `=0.1.0-alpha.8`. Pass the API
key from your secret manager and the exact inbox address. The client uses a
fixed HTTPS origin and a bounded transport. Its credentials stay out of `Debug`.

```rust,no_run
use channelkit::http::ReqwestTransport;
use channelkit_agentmail::{AgentMail, MessagePage};
use std::sync::Arc;

async fn first_page(key: String, inbox: String) -> channelkit::Result<MessagePage> {
    let transport = Arc::new(ReqwestTransport::new()?);
    let mail = AgentMail::new(key, inbox, transport)?;
    mail.verify_inbox().await?;
    mail.list_received("2026-01-01T00:00:00Z", None).await
}
```

Replace the sample date with your last saved checkpoint. This example only reads mail.

## Read messages progressively

| Task | Call | What to keep |
| --- | --- | --- |
| Bind a mailbox | `verify_inbox()` | The verified inbox ID |
| Find new messages | `list_received(after, page)` | Up to 100 summaries in ascending order and `next_page_token` |
| Read a selected body | `get_message(message_id)` | Inbox, thread and message IDs alongside the content |

Use the same `after` value while following page tokens. Inspect the preview before
fetching a full body. The client checks the inbox and message identity on full
reads. Attachments expose metadata only.

## Accept a webhook

1. Pass the original request bytes, Svix signing secret, expected inbox and trusted
   Unix time to `verify_received`. It checks the signature and a five-minute window.
2. Process only `message.received`. Receipts and security notifications do not start agent work.
3. Persist the event ID and the inbox/message pair before acknowledging delivery.
   Deduplicate redeliveries and reconcile gaps against the inbox history.

> **Check the sender separately.** A valid signature identifies the webhook provider.
> Your application decides who can read a thread or trigger an action.

## Route plus addresses

```rust
use channelkit_agentmail::recipient_tag;

let tag = recipient_tag("help@example.com", "help+billing@example.com");
assert_eq!(tag, Some("billing"));
```

Keep the original recipient for routing. The alias shares the base inbox's identity
and quota. A tag grants no permissions.

## Send or reply

Build an `EmailSend` with explicit recipients, a subject, plain text and optional
HTML. Save the complete intent and a stable idempotency key **before sending**.
Replies keep the original subject, disable reply-all and mark the message as an
automatic reply.

| Outcome | Next step |
| --- | --- |
| Accepted | Save the message and thread references from the receipt. |
| Definite rate limit | Respect the provider's retry advice. |
| `DeliveryUnknown` | Check provider history before retrying. A timeout, server error or unreadable response may follow an accepted send. |

The client never retries a send automatically. The host owns recovery and any
long-running approval process. Chat streaming and attachment transfer are outside this API.

## Test the integration

```sh
cargo test -p channelkit-agentmail
```

The default suite uses synthetic signatures and transport fixtures. The ignored
`live` test needs `AGENTMAIL_API_KEY` and `AGENTMAIL_TEST_INBOX`. It sends only
to a unique plus alias of the designated inbox, checks both body formats and
repeats the same idempotent request.

The November 25, 2026 test confirmed plus delivery and duplicate suppression.
Verify provider-origin webhook delivery separately through your own endpoint.
