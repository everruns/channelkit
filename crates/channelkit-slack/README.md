# Slack for Channelkit

Handle mentions, direct messages and interactive cards. Reply in threads, stream answers and work with Slack files.

[Integration guide](docs/slack.md) · [Rust API](https://docs.rs/channelkit-slack/0.1.0-alpha.8/channelkit_slack/) · [crates.io](https://crates.io/crates/channelkit-slack) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-slack = "=0.1.0-alpha.8"
```

## Connect a workspace

Set `SLACK_TEAM_ID`, `SLACK_BOT_TOKEN` and `SLACK_SIGNING_SECRET` in your host. Invite the bot to the target channel.

| Task | How it works |
| --- | --- |
| Signed HTTP | Pass original bytes and headers to `receive`. Accept events before returning the response. |
| Socket Mode | Pass authenticated envelopes to `receive_socket_mode`. Your host manages the connection. |
| Replies | Send Block Kit cards or Markdown. Native streaming requires an eligible DM thread. |

> Keep the confirmed message references if a long reply stops partway through. Reconcile the remaining output before sending more.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-slack
```
