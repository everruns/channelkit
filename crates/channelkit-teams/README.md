# Microsoft Teams for Channelkit

![A Teams message receives a reply in the original conversation.](docs/flow.svg)

Verify Bot Connector activities and reply with text or Adaptive Cards in a trusted Teams tenant.

[Integration guide](docs/teams.md) · [Channelkit](https://github.com/everruns/channelkit)

> **Source only.** This adapter is available in the Channelkit checkout.
> Run the offline tests below to explore it without a live account.

## Configure a bot

Install the bot in a designated tenant and pin the app ID, tenant ID and trusted connector service URL. Supply a Bot Connector access token.

## Reply to an activity

After authorizing the user and conversation, keep the original activity as the reply context.

```rust
use channelkit::{Adapter, Content, Message, Receipt, Result};
use channelkit_teams::Teams;

async fn project(bot: &Teams, activity: &Message) -> Result<Receipt> {
    bot.reply(activity, Content::Text("Project Atlas".into())).await
}
```

## Handle the activity lifecycle

| Task | How it works |
| --- | --- |
| Signing keys | Fetch Microsoft signing keys and refresh the trusted set at least every 24 hours. |
| Activities | Verify the token, tenant and service URL before routing messages, actions or reactions. |
| Replies | Keep the native conversation and activity IDs to reply, edit or remove a message. |

> Live messaging still requires a licensed test tenant and a designated conversation.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-teams
```
