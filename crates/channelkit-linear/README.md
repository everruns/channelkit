# Linear for Channelkit

![A Linear Agent Session requests input before assigning an issue.](docs/flow.svg)

Reply to issue comments or report progress and request input inside Linear Agent Sessions.

[Integration guide](docs/linear.md) · [Rust API](https://docs.rs/channelkit-linear/0.1.0-alpha.7/channelkit_linear/) · [crates.io](https://crates.io/crates/channelkit-linear) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-linear = "=0.1.0-alpha.7"
```

This adapter was last published at alpha.7. Its dependency range includes core alpha.8.

## Connect a workspace

Configure the organization ID, app user ID, OAuth access token and webhook secret. Subscribe to Comment or Agent Session events for your workflow.

## Ask for input

Use an issue-bound session key. Save the pending decision in your application and verify the actor before resuming work.

```rust
use channelkit::{ConversationKey, Receipt, Result};
use channelkit_linear::{Activity, Linear};

async fn ask(app: &Linear, session: &ConversationKey) -> Result<Receipt> {
    app.activity(session, Activity::Elicitation, "Assign to me?").await
}
```

## Choose a destination

| Task | How it works |
| --- | --- |
| Issue discussion | Use the issue ID as the channel and omit the thread. |
| Comment reply | Target `comment:ROOT_ID` for an existing discussion. |
| Agent Session | Target `session:SESSION_ID` and append a thought, response, elicitation or error. |

> Session activities are append-only. Edit and delete operations apply to comments.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-linear
```
