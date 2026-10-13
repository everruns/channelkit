# Channelkit

An async Rust library for coordinating messaging channels and connecting them to application-owned agents.

Channelkit runs inside your application. It includes no hosted service, database, database driver, migrations, or durable job system. Your application owns its server, persistence, queues, and recovery policy.

The Rust workspace is implemented and usable as a development snapshot. It has not
been published to crates.io. The [implementation plan](PLAN.md) describes the full
release target; the [verification status](knowledge/operations/status.md) separates
implemented behavior, measured evidence, and remaining release gates.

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

## Provider coverage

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
- [Agent integration skill](skills/channelkit/SKILL.md), [canonical knowledge](knowledge/index.md), [current evidence and gaps](knowledge/operations/status.md)

```console
just check        # format, clippy, tests, knowledge/docs/policy checks
just coverage     # production line coverage must be >= 95%
just example      # deterministic two-provider echo, no credentials
just package      # crate archives + isolated registry-only consumer
just site         # Rustdoc, canonical Markdown, skill discovery and digests
just adopter      # disposable consumer against a local Everruns checkout
```

Integration tests run independently signed webhooks through the coordinator and real
loopback HTTP. They cover provider errors, partial delivery, concurrency, cancellation,
scoping, media destinations, and bounds. Doctests check public APIs and invalid macro
usage. The full Slack/WhatsApp live release gates require designated credentials and
provider-origin evidence; missing prerequisites fail instead of silently skipping.

Public hosting and a registry release are still pending. `just site` builds the
reviewable documentation artifact locally; it does not publish it.

## Development and contributions

Pull requests are not accepted during initial development. Maintainers make small changes, merge directly to main, and use clear Conventional Commit messages. Required checks and green CI remain part of the process.

Issues and feedback are welcome. Public code contributions may open after the library becomes stable through an explicit maintainer decision.
