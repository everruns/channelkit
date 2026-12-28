# X for Channelkit

![A direct message gets a private reply.](docs/flow.svg)

Route public mentions and replies separately from private messages. Publish replies, like posts and delete public posts.

[Integration guide](docs/x.md) · [Channelkit](https://github.com/everruns/channelkit)

> **Source only.** This adapter is available in the Channelkit checkout.
> Run the offline tests below to explore it without a live account.

## Connect an account

Use Account Activity webhooks, a numeric account ID, a user-context OAuth token and the consumer secret. Confirm endpoint access and a spending limit before live calls.

## Keep replies private

Start with a verified message from an authorized peer. Reject public destinations before calling the adapter.

```rust
use channelkit::{Adapter, Content, Error, Message, Receipt, Result};
use channelkit_x::X;

async fn help(app: &X, message: &Message) -> Result<Receipt> {
    if !message.reference.conversation.channel.starts_with("dm:") {
        return Err(Error::Scope);
    }
    app.reply(message, Content::Text("What happened?".into())).await
}
```

## Separate public and private traffic

| Task | How it works |
| --- | --- |
| Public conversation | Use channel `public` and the root post ID as the thread. |
| Private conversation | Use `dm:PEER_USER_ID` with no thread. A failed DM stays private. |
| Webhook retries | Persist semantic event IDs because signed Account Activity POSTs carry no timestamp. |

> Live messaging requires approved spending and an opted-in test recipient. Group and encrypted X Chat are unsupported.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-x
```
