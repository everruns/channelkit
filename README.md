# Channelkit

[![CI workflow](https://img.shields.io/badge/CI-GitHub_Actions-2088ff?logo=githubactions&logoColor=white)](https://github.com/everruns/channelkit/actions/workflows/ci.yml)
[![Coverage gate: at least 95%](https://img.shields.io/badge/coverage_gate-%E2%89%A595%25-2088ff)](.github/workflows/ci.yml)
[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95%2B-dc6b35?logo=rust)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3c9c51)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/channelkit?include_prereleases)](https://crates.io/crates/channelkit)
[![docs.rs](https://img.shields.io/docsrs/channelkit/0.1.0-alpha.8)](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/)

**Async Rust messaging for application-owned agents.**

[Getting started](crates/channelkit/docs/getting-started.md) ·
[Channel guides](docs/README.md) ·
[Python](bindings/python/README.md) ·
[Node.js](bindings/node/README.md) ·
[Agent skill](skills/channelkit/SKILL.md) ·
[Release status](knowledge/operations/status.md)

Subscribe to threads, handle mentions and direct messages, send rich replies, stream
agent output, and turn reactions and buttons into typed feedback. Bring your own
agent runner and application data.

Channelkit runs inside your application. It includes no hosted service, database,
database driver, migrations, or durable job system. Your application owns its server,
persistence, queues, and recovery policy.

> **Rust alpha.** Use `0.1.0-alpha.8` for core, Slack, WhatsApp, Discord, Web and AgentMail.
> GitHub and Linear require the alpha.7 set. Teams and X are source-only.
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

To try all four demos, install [rustup](https://rustup.rs/) and a C toolchain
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

## Python and Node.js bindings

| Package | Install |
| --- | --- |
| [Python](bindings/python/README.md) | `python -m pip install channelkit==0.1.0a1` |
| [Node.js and TypeScript](bindings/node/README.md) | `npm install @everruns/channelkit` |

Both packages use the Rust Slack and WhatsApp adapters.
The unscoped npm name belongs to a different project.
These initial bindings cover signed ingress, content, scoped outbound operations,
reactions and explicit WhatsApp templates. The coordinator, durable hooks, streaming,
media and other provider bindings remain Rust-only. Each host owns HTTP acceptance,
authorization, persistence and agents. See the package guides for platform support.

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

This handler follows a thread after a mention, echoes the message and adds a reaction.
The same handler can respond to direct messages and later replies in subscribed threads.

```rust
use channelkit::{Channels, MessageContext};
use channelkit_slack::Slack;
use channelkit_whatsapp::WhatsApp;

async fn echo(ctx: MessageContext) -> channelkit::Result<()> {
    ctx.thread().subscribe().await?;
    let sent = ctx.thread().post(format!("echo: {}", ctx.message().text)).await?;
    sent.like().await?;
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
For a smaller AgentChat-style integration use `.on_message(echo)`. Hosts with existing
dispatch can use adapters directly.

The `channels!` and `card!` macros use the same builders and validation as ordinary
Rust. See the [getting started guide](crates/channelkit/docs/getting-started.md).

## Slack and WhatsApp details

| Operation | Slack | WhatsApp Business Cloud API |
| --- | --- | --- |
| Signed ingress | Events, mentions, DMs, actions, commands, lifecycle | Full matching batches, messages, actions, reactions, statuses |
| Rich replies | Text, Markdown, Block Kit cards | Text, reply buttons, lists, approved templates |
| Reactions/likes | Add and explicit emoji removal | Set and clear |
| History | Native pagination and observed history | Observed history; no native history API |
| Streaming | Native DM-thread stream; post/edit elsewhere | Bounded buffered contextual reply |
| Media | External uploads, guarded downloads | Multipart uploads, guarded downloads, media sends |
| Edit/delete | Native | Unsupported |

Provider capabilities and typed errors preserve differences. WhatsApp contextual
replies check the 24-hour window. Delivery acceptance is distinct from delivered/read
status. Unknown or partial send acceptance is returned to the host without automatic
retries. Slack native streaming and working indicators depend on its agent surface
and scopes. The host manages Socket Mode connections, OAuth provisioning and
stream rotation.

Telegram and other Russian messaging channels are permanently excluded from official
adapters, features, dependencies, examples, documentation recommendations, and roadmap.

## Documentation and verification

- [Getting started](crates/channelkit/docs/getting-started.md) and [all nine channel guides](docs/README.md)
- [Embedding and Everruns](docs/embedding.md), [security](docs/security.md), [live tests and Doppler](docs/live-testing.md)
- [HTTP and SQLite host example](docs/webhook-service.md): webhook acceptance, durable inbox, approval and restart recovery
- [Durable HITL example](docs/hitl.md): Slack and WhatsApp approval/resumption across separate processes, using public APIs
- [Agent integration skill](skills/channelkit/SKILL.md), [canonical knowledge](knowledge/index.md), [current evidence and gaps](knowledge/operations/status.md)

```console
just check        # format, clippy, tests, knowledge/docs/policy checks
just coverage     # production line coverage must be >= 95%
just coverage-host # HTTP/SQLite example separately must reach >= 95%
just example      # echo, provider tour, file HITL, HTTP/SQLite host; no credentials
just package      # crate archives + isolated registry-only consumer
just site         # Rustdoc, canonical Markdown, skill discovery and digests
just adopter      # disposable consumer against a local Everruns checkout
```

Tests exercise signed webhooks, loopback HTTP, partial delivery and cancellation.
The [release playbook](knowledge/operations/release.md) lists the additional live
evidence required for a full v0.1 release. `just site` builds local documentation.
Published Rust guides are available on [docs.rs](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).

## Sources of inspiration

The following projects inform Channelkit's design. Thank you to their maintainers and contributors.

| Project | Influence on Channelkit |
| --- | --- |
| [AgentChat by BerriAI](https://github.com/BerriAI/agentchat) | A small, runner-independent API connecting normalized messages and conversation context to application-owned agents. |
| [Chat SDK by Vercel](https://chat-sdk.dev/) | The main inspiration for threads, subscriptions, event handlers, reactions, rich replies, and cross-platform streaming. |
| [Slack Bolt](https://github.com/slackapi/bolt-js) | Event listeners, request acknowledgement, middleware, and contextual reply operations. |
| [Slack Morphism for Rust](https://github.com/abdolence/slack-morphism-rust) | Typed Slack API models, transport integration, and native Rust provider ergonomics. |
| [Poise](https://github.com/serenity-rs/poise) | Typed handler context, shared application data, and macros that turn ordinary Rust functions into command definitions. |
| [PyWa](https://github.com/david-lev/pywa) | WhatsApp-specific message and update types, composable filters, interactions, templates, and delivery receipts. |
| [Axum](https://github.com/tokio-rs/axum) | Explicit composition, typed shared data, and an optional HTTP integration that fits an existing server. |
| [Bashkit](https://github.com/everruns/bashkit) | Repository organization, agent guidance, canonical knowledge, tested examples, public documentation, and verified releases. |
| [Everruns](https://github.com/everruns/everruns) | Rust Slack implementation experience and the first adopter for integration, reliability, and live testing. |

These are design references, not a list of dependencies or supported channels. Channelkit's public semantics remain closest to AgentChat and Chat SDK. Everruns is an adopter; its execution engine and session model do not define the library's API.

The [design decisions](knowledge/foundations/design.md) explain how these sources shaped the API. Any reused code must retain its applicable license and attribution notices.

## Development and contributions

Pull requests are not accepted during initial development. Maintainers make small changes, merge directly to main, and use clear Conventional Commit messages. Required checks and green CI remain part of the process.

See [development setup](CONTRIBUTING.md) for prerequisites and local checks.
[Issues and feedback](https://github.com/everruns/channelkit/issues) are welcome.
Please [report security issues privately](SECURITY.md).
