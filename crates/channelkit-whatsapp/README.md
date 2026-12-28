# WhatsApp for Channelkit

![A customer asks about an order and receives a contextual delivery estimate.](docs/flow.svg)

Receive WhatsApp Business Cloud API messages and status updates. Send contextual replies, interactive lists and approved templates.

[Integration guide](docs/whatsapp.md) · [Rust API](https://docs.rs/channelkit-whatsapp/0.1.0-alpha.8/channelkit_whatsapp/) · [crates.io](https://crates.io/crates/channelkit-whatsapp) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-whatsapp = "=0.1.0-alpha.8"
```

## Connect a business number

Configure `WHATSAPP_PHONE_NUMBER_ID`, `WHATSAPP_ACCESS_TOKEN`, `WHATSAPP_APP_SECRET` and `WHATSAPP_VERIFY_TOKEN`. Subscribe your HTTPS endpoint to messages.

## Quote an incoming message

Pass the verified customer message to `reply`. The adapter checks the original timestamp against the customer-service window.

```rust
use channelkit::{Content, Message, Receipt, Result};
use channelkit_whatsapp::WhatsApp;

async fn delivery_eta(app: &WhatsApp, order: &Message) -> Result<Receipt> {
    app.reply(order, Content::Text("It arrives Friday.".into())).await
}
```

## Choose a reply or a template

| Task | How it works |
| --- | --- |
| Verify the endpoint | Use the verification token for the GET challenge and the app secret for signed POST bodies. |
| Reply to a customer | `reply` quotes the incoming message and checks the customer-service window. |
| Start a conversation | Call `send_template` with an approved template, language and opted-in recipient. |

> API acceptance gives you a message reference. Track delivery and read status through subsequent webhooks.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-whatsapp
```
