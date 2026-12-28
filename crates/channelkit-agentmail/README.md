# AgentMail for Channelkit

![A billing alias routes an invoice request to a threaded email reply.](docs/flow.svg)

Read inbox previews, verify incoming email and send threaded replies with plain text and HTML.

[Integration guide](docs/agentmail.md) · [Rust API](https://docs.rs/channelkit-agentmail/0.1.0-alpha.8/channelkit_agentmail/) · [crates.io](https://crates.io/crates/channelkit-agentmail) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-agentmail = "=0.1.0-alpha.8"
```

## Connect an inbox

Pass an API key, an exact inbox address and a bounded HTTP transport to `AgentMail::new`. Call `verify_inbox` before you bind the mailbox.

## Preview the inbox

This read-only example returns the first page of received messages since a UTC timestamp.

```rust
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

## Work with a message

| Task | How it works |
| --- | --- |
| Route incoming mail | `verify_received` checks the Svix signature. `recipient_tag` extracts a plus alias. |
| Read selectively | Page through `list_received`, then call `get_message` for the bodies you need. |
| Reply safely | Choose recipients explicitly and save a stable idempotency key before sending. |

> Email uses a dedicated client. A verified webhook or a plus address alone cannot authorize a sender.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-agentmail
```
