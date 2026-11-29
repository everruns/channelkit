# Channelkit

[![CI workflow](https://img.shields.io/badge/CI-GitHub_Actions-2088ff?logo=githubactions&logoColor=white)](https://github.com/everruns/channelkit/actions/workflows/ci.yml)
[![Coverage gate: at least 95%](https://img.shields.io/badge/coverage_gate-%E2%89%A595%25-2088ff)](.github/workflows/ci.yml)
[![Rust 1.95+](https://img.shields.io/badge/Rust-1.95%2B-dc6b35?logo=rust)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3c9c51)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/channelkit?include_prereleases)](https://crates.io/crates/channelkit)
[![docs.rs](https://img.shields.io/docsrs/channelkit/0.1.0-alpha.8)](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/)

**Async Rust messaging for application-owned agents.**

[Getting started](crates/channelkit/docs/getting-started.md) ·
[Slack](crates/channelkit-slack/docs/slack.md) ·
[WhatsApp](crates/channelkit-whatsapp/docs/whatsapp.md) ·
[Agent skill](skills/channelkit/SKILL.md) ·
[Release status](knowledge/operations/status.md)

Subscribe to threads, handle mentions and direct messages, send rich replies, stream
agent output, and turn reactions and buttons into typed feedback. Bring your own
agent runner and application data.

Channelkit runs inside your application. It includes no hosted service, database,
database driver, migrations, or durable job system. Your application owns its server,
persistence, queues, and recovery policy.

**Rust alpha: `0.1.0-alpha.8`.** The registry scope covers the core, Slack, WhatsApp,
Discord, Web and AgentMail. GitHub and Linear stay at their published `0.1.0-alpha.7`;
Teams and X remain source-only. All are excluded from this publication. API compatibility is not yet stable; provider-origin inbound,
delivery/read and deployed-adopter proof remain pending. The [verification status](knowledge/operations/status.md) records
the evidence and remaining gates; the [implementation plan](PLAN.md) describes the
wider release target.

## Providers

| Provider | Conversations and input | Output and feedback |
| --- | --- | --- |
| [Slack](crates/channelkit-slack/docs/slack.md) | Signed events, DMs, mentions, threads and controls | Rich cards, reactions, media, conditional native streaming |
| [WhatsApp](crates/channelkit-whatsapp/docs/whatsapp.md) | Signed Business Cloud webhooks, replies and delivery events | Interactive replies, reactions, media and explicit templates |
| [Discord](crates/channelkit-discord/docs/discord.md) | Signed commands/buttons; host-owned Gateway messages and reactions | Replies, cards, reactions, edit/delete, history and typing |
| [Microsoft Teams — source-only](crates/channelkit-teams/docs/teams.md) | Verified Bot Connector activities, cards and reactions | Replies, Adaptive Cards, reactions, edit/delete and typing |
| [GitHub](crates/channelkit-github/docs/github.md) | Signed issue/PR comments and review threads | Markdown comments, reactions, edit/delete and history |
| [Linear](crates/channelkit-linear/docs/linear.md) | Signed comments and issue-bound Agent Sessions | Comment replies/reactions; thought, response, elicitation and error activities |
| [X — source-only](crates/channelkit-x/docs/x.md) | Signed public mentions/replies, DMs and likes | Public replies, private messages, likes and public deletion |
| [AgentMail](crates/channelkit-agentmail/docs/agentmail.md) | Signed incoming email, bounded previews and progressive reads | Text/HTML, explicit recipients, idempotent sends and replies |
| [Web](crates/channelkit-web/docs/web.md) | Host-authenticated AI SDK/AG-UI user input and explicit actions | Native bounded streaming through a host-owned SSE sink |

Capabilities are operation-specific. All adapters have authenticated fixtures and real
loopback HTTP contracts. Slack has a full designated live API suite; WhatsApp has
approved-template acceptance; Discord, GitHub and Linear have acceptance/cleanup
proof. Teams and X have authentication-only proof and incomplete messaging setup.
Provider guides document setup, identity, limitations, and executable examples.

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

With repository access, try the offline examples without credentials:

```console
git clone https://github.com/everruns/channelkit.git
cd channelkit
cargo run -p channelkit-echo -- --offline
cargo run -p channelkit-providers -- --offline
cargo run -p channelkit-webhook-service -- demo
```

Repository access is currently required. The checkout pins its development toolchain;
the library crates target Rust 1.95 or newer. The echo demo dispatches synthetic Slack
and WhatsApp input. The provider tour exercises simulated Discord, Teams, GitHub,
Linear and X delivery, plus authenticated Web input through a handler to SSE output. For application integration, dependencies, and webhook wiring,
follow the [getting started guide](crates/channelkit/docs/getting-started.md).

## API

`Channels` coordinates adapters, subscriptions, event routing, and delivery. Applications supply their own agent runner and shared data.

The public model centers on channels, threads, messages, users, reactions, and interactive actions. Handlers can follow a thread after a mention, respond to direct messages, post formatted replies, stream agent output, and process feedback. Provider capabilities describe the differences between platforms.

The design offers ordinary Rust builders and small convenience macros such as `channels!` and `card!`. Application services and configuration are supplied through `.data(...)`. Bounded in-memory state supports simple subscription/routing behavior; optional host-supplied state hooks support applications that need persistence. Provider adapters can also be used directly.

```rust,no_run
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
and scopes. Socket Mode, OAuth provisioning, stream rotation, and a general progress
DSL remain open requirements in this snapshot.

Telegram and other Russian messaging channels are permanently excluded from official
adapters, features, dependencies, examples, documentation recommendations, and roadmap.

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

The [implementation plan](PLAN.md) records which ideas to adopt, which provider differences to preserve, and the tests required before stabilizing the API. Any reused code must retain its applicable license and attribution notices.

## Documentation and verification

- [Getting started](crates/channelkit/docs/getting-started.md), [Slack](crates/channelkit-slack/docs/slack.md), [WhatsApp](crates/channelkit-whatsapp/docs/whatsapp.md)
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

Integration tests run independently signed webhooks through the coordinator and real
loopback HTTP. They cover provider errors, partial delivery, concurrency, cancellation,
scoping, media destinations, and bounds. Doctests check public APIs and invalid macro
usage. The full v0.1 release gate requires provider-origin evidence for every
external adapter. This alpha uses its explicit publication scope and separate API
acceptance gates; it does not satisfy the full v0.1 gate. Explicitly invoked live
tests fail on missing prerequisites.

The public API/packaged guides are served by docs.rs after registry publication.
The standalone documentation site remains a local artifact; `just site` builds the
reviewable documentation artifact locally; it does not publish it.

## Development and contributions

Pull requests are not accepted during initial development. Maintainers make small changes, merge directly to main, and use clear Conventional Commit messages. Required checks and green CI remain part of the process.

Issues and feedback are welcome. Public code contributions may open after the library becomes stable through an explicit maintainer decision.

## Python and Node.js bindings

Native direct-adapter bindings share the Rust Slack and WhatsApp implementations:
[Python API and examples](bindings/python/README.md) ·
[Node.js/TypeScript API and examples](bindings/node/README.md).

Python package: `channelkit` (`0.1.0a1`). npm package: `@everruns/channelkit`
(`0.1.0-alpha.5`; the unscoped npm name belongs to a different project).
These initial bindings cover signed ingress, content, scoped outbound operations,
reactions and explicit WhatsApp templates. The coordinator, durable hooks, streaming,
media and other provider bindings remain Rust-only. Each host owns HTTP acceptance,
authorization, persistence and agents. See the package guides for platform support.
