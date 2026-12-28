# Linear for Channelkit

Reply to issue comments or report progress and request input inside Linear Agent Sessions.

[Integration guide](docs/linear.md) · [Rust API](https://docs.rs/channelkit-linear/0.1.0-alpha.7/channelkit_linear/) · [crates.io](https://crates.io/crates/channelkit-linear) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.7"
channelkit-linear = "=0.1.0-alpha.7"
```

Keep the core and adapters on alpha.7 when using this published version.

## Connect a workspace

Configure the organization ID, app user ID, OAuth access token and webhook secret. Subscribe to Comment or Agent Session events for your workflow.

| Task | How it works |
| --- | --- |
| Issue discussion | Use the issue ID as the channel and omit the thread. |
| Comment reply | Target `comment:ROOT_ID` for an existing discussion. |
| Agent Session | Target `session:SESSION_ID` and append a thought, response, elicitation or error. |

> An elicitation asks for input. Save pending work in the host and verify the actor and session before continuing.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-linear
```
