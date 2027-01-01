# ![Channelkit](docs/visuals/channelkit.svg)

[![CI workflow](https://img.shields.io/badge/CI-GitHub_Actions-2088ff?logo=githubactions&logoColor=white)](https://github.com/everruns/channelkit/actions/workflows/ci.yml)
[![Coverage gate: at least 95%](https://img.shields.io/badge/coverage_gate-%E2%89%A595%25-2088ff)](.github/workflows/ci.yml)
[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95%2B-dc6b35?logo=rust)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3c9c51)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/channelkit?include_prereleases)](https://crates.io/crates/channelkit)
[![docs.rs](https://img.shields.io/docsrs/channelkit/0.1.0-alpha.8)](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/)

[Getting started](crates/channelkit/docs/getting-started.md) ·
[Channel guides](docs/README.md) ·
[Python](bindings/python/README.md) ·
[Node.js](bindings/node/README.md) ·
[Agent skill](skills/channelkit/SKILL.md) ·
[Release status](knowledge/operations/status.md)

**Build a messaging agent in your application.** Rust supports all nine integrations,
including browser streaming and email. Python and Node.js support Slack and WhatsApp.
Your application owns the agent, server, permissions and storage.

> **Rust alpha.** Use `0.1.0-alpha.8` for core, Slack, WhatsApp, Discord, Web and AgentMail.
> Use the alpha.7 GitHub and Linear adapters with core alpha.8. Teams and X are source-only.
> [See remaining release work](knowledge/operations/roadmap.md).

## Quick start

Add only the published providers your application needs (Rust 1.95 or newer):

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-slack = "=0.1.0-alpha.8"
channelkit-whatsapp = "=0.1.0-alpha.8"
```

[Versioned public guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/) ·
[Portable agent skill](https://docs.rs/crate/channelkit/0.1.0-alpha.8/source/skills/channelkit/SKILL.md).

### Try it without credentials

To try the demos, install [rustup](https://rustup.rs/) and a C toolchain
for bundled SQLite. The first build downloads Rust and Cargo dependencies.
The demos use synthetic data and need no provider credentials.

```console
git clone https://github.com/everruns/channelkit.git
cd channelkit
cargo run --locked -p channelkit-echo -- --offline
cargo run --locked -p channelkit-hitl -- demo
cargo run --locked -p channelkit-providers -- --offline
cargo run --locked -p channelkit-webhook-service -- demo
```

The checkout pins Rust 1.97. [Explore the demos](docs/README.md#try-a-local-example)
or [connect a webhook](crates/channelkit/docs/getting-started.md#request-lifecycle).

## Generated UI

Run `just charts` to build the [interactive chart gallery](docs/charts.md) and
light and dark PNG and SVG examples. The source tree includes ChartSpec v1
for sharing portable plots with Tuika.

[Build a release review](docs/ui.md) from one set of typed blocks. Run `just ui`
and open `target/channelkit-ui.html` to try the confirmation dialog and compare
the custom view with the Slack payload and Markdown fallback.

In the source tree, run `just ui-playground` for a deployment form and action
inspector. The [generated UI guide](docs/ui.md) covers provider-specific schemas,
strict interaction delivery and revisioned updates.

[![Interactive release review with checks, timings and two actions](docs/visuals/release-ui.png)](docs/ui.md)

## Python and Node.js bindings

| Package | Install |
| --- | --- |
| [Python](bindings/python/README.md) | `python -m pip install channelkit==0.1.0a1` |
| [Node.js and TypeScript](bindings/node/README.md) | `npm install @everruns/channelkit` |

Both bindings support signed webhooks, replies, reactions and explicit WhatsApp
templates. Use Rust for the coordinator, state hooks, streaming and media.
The unscoped npm name belongs to a different project.

## Providers

Open a guide below for setup, examples and provider limits. See [all documentation](docs/README.md) for host integration and local demos.

| Provider | Conversations and input | Output and feedback |
| --- | --- | --- |
| [Slack](docs/slack.md) | Signed events, DMs, mentions, threads and controls | Rich cards, reactions, media, conditional native streaming |
| [WhatsApp](docs/whatsapp.md) | Signed Business Cloud webhooks, replies and delivery events | Interactive replies, reactions, media and explicit templates |
| [Discord](docs/discord.md) | Signed commands/buttons; host-owned Gateway messages and reactions | Replies, cards, reactions, edit/delete, history and typing |
| [Microsoft Teams — source-only](docs/teams.md) | Verified Bot Connector activities, cards and reactions | Replies, Adaptive Cards, reactions, edit/delete and typing |
| [GitHub](docs/github.md) | Signed issue/PR comments and review threads | Markdown comments, reactions, edit/delete and history |
| [Linear](docs/linear.md) | Signed comments and issue-bound Agent Sessions | Comment replies/reactions; thought, response, elicitation and error activities |
| [X — source-only](docs/x.md) | Signed public mentions/replies, DMs and likes | Public replies, private messages, likes and public deletion |
| [AgentMail](docs/agentmail.md) | Signed incoming email, bounded previews and progressive reads | Text/HTML, explicit recipients, idempotent sends and replies |
| [Web](docs/web.md) | Host-authenticated AI SDK/AG-UI user input and explicit actions | Native bounded streaming through a host-owned SSE sink |

[Verification status](knowledge/operations/status.md) distinguishes local contracts, provider API results and outstanding inbound tests.

## API

This handler follows a thread after a mention and echoes the message.
The same handler can respond to direct messages and later replies in subscribed threads.

```rust
use channelkit::{Channels, MessageContext};
use channelkit_slack::Slack;
use channelkit_whatsapp::WhatsApp;

async fn echo(ctx: MessageContext) -> channelkit::Result<()> {
    ctx.thread().subscribe().await?;
    ctx.thread().post(format!("echo: {}", ctx.message().text)).await?;
    Ok(())
}

fn channels() -> channelkit::Result<Channels> {
    Channels::builder()
        .adapter(Slack::from_env("workspace")?)
        .adapter(WhatsApp::from_env("business")?)
        .on_new_mention(echo)
        .on_subscribed_message(echo)
        .on_direct_message(echo)
        .build()
}
```

The host verifies/normalizes incoming requests through `Channels::receive`, accepts
work according to its own policy, returns the provider response, and explicitly
calls `dispatch`. Constructing `Channels` starts no listener or background worker.
For a single default message handler use `.on_message(echo)`. Hosts with existing
dispatch can use adapters directly.

The `channels!` and `card!` macros use the same builders and validation as ordinary
Rust. See the [getting started guide](crates/channelkit/docs/getting-started.md).

## Delivery and recovery

A successful send confirms provider acceptance. Delivery and read events can arrive
later. Save confirmed message references from `PartialDelivery` and reconcile
`DeliveryUnknown` before retrying. [Recovery guidance](docs/security.md#recover-without-duplicating-a-reply)

## Documentation and verification

- [Getting started](crates/channelkit/docs/getting-started.md) and [all nine channel guides](docs/README.md)
- [Embedding in an existing host](docs/embedding.md), [security](docs/security.md), [live tests and Doppler](docs/live-testing.md)
- [HTTP and SQLite host example](docs/webhook-service.md): webhook acceptance, durable inbox, approval and restart recovery
- [Durable HITL example](docs/hitl.md): Slack and WhatsApp approval/resumption across separate processes, using public APIs
- [Agent integration skill](skills/channelkit/SKILL.md), [canonical knowledge](knowledge/index.md), [current evidence and gaps](knowledge/operations/status.md)

## Sources of inspiration

[AgentChat](https://github.com/BerriAI/agentchat) and [Chat SDK](https://chat-sdk.dev/)
inspired the handler and thread APIs. [Slack Bolt](https://github.com/slackapi/bolt-js),
[Slack Morphism](https://github.com/abdolence/slack-morphism-rust),
[Poise](https://github.com/serenity-rs/poise), [PyWa](https://github.com/david-lev/pywa),
[Axum](https://github.com/tokio-rs/axum) and [Everruns](https://github.com/everruns/everruns)
also shaped the [design decisions](knowledge/foundations/design.md).

## Development and contributions

Pull requests are not accepted during initial development. Maintainers make small changes, merge directly to main, and use clear Conventional Commit messages. Required checks and green CI remain part of the process.

See [development setup](CONTRIBUTING.md) for prerequisites and local checks.
Browse [Channelkit](https://everruns.com/channelkit/) or run `just site` to build the [Cloudflare site](site/README.md).
[Issues and feedback](https://github.com/everruns/channelkit/issues) are welcome.
Please [report security issues privately](SECURITY.md).
