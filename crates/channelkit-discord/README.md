# Discord for Channelkit

![A status command completes with a response in the original interaction.](docs/flow.svg)

Handle slash commands, buttons and Gateway messages in a Discord guild. Send replies, edit cards and manage reactions.

[Integration guide](docs/discord.md) · [Rust API](https://docs.rs/channelkit-discord/0.1.0-alpha.8/channelkit_discord/) · [crates.io](https://crates.io/crates/channelkit-discord) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-discord = "=0.1.0-alpha.8"
```

## Connect a guild

Install your application in the guild. Supply the application, guild and bot IDs, bot token and Ed25519 public key. Enable the Gateway intents you need.

## Complete a deferred command

After your host returns the deferred acknowledgement, pass the saved command message to `reply`. A new channel post would leave the command pending.

```rust
use channelkit::{Adapter, Content, Message, Receipt, Result};
use channelkit_discord::Discord;

async fn status(bot: &Discord, command: &Message) -> Result<Receipt> {
    bot.reply(command, Content::Text("All systems online.".into())).await
}
```

## Handle interactions and events

| Task | How it works |
| --- | --- |
| HTTP interactions | `receive` checks signed requests and prepares the acknowledgement. |
| Deferred commands | Acknowledge within Discord’s deadline and retain the interaction token securely. |
| Gateway events | Feed authenticated dispatches to `receive_gateway_dispatch`. The host manages heartbeats and resume. |

> Keep interaction tokens private. The default store holds up to 1,024 tokens for 14 minutes. Expired replies fail with `ReplyWindowClosed`.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-discord
```
