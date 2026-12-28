# Channelkit for Rust

![A mention starts a subscription and the handler replies in the same thread.](docs/flow.svg)

[![MIT](https://img.shields.io/badge/license-MIT-3c9c51)](https://opensource.org/license/mit)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-dc6b35)](https://www.rust-lang.org/)

Route mentions, direct messages, thread replies and feedback through one set of async Rust handlers.
Use `Channels` for routing or call a provider directly from your existing runtime.

[Getting started](docs/getting-started.md) · [Channel guides](https://github.com/everruns/channelkit/tree/main/docs) · [API reference](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/)

## Install

The alpha API can change. Add the core and the adapters you need using exact prerelease versions.

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-slack = "=0.1.0-alpha.8"
```

## Follow a thread

```rust
use channelkit::{Channels, MessageContext};
use channelkit_slack::Slack;

async fn echo(ctx: MessageContext) -> channelkit::Result<()> {
    ctx.thread().subscribe().await?;
    ctx.thread().post(ctx.message().text.clone()).await?;
    Ok(())
}

fn channels(slack: Slack) -> channelkit::Result<Channels> {
    Channels::builder()
        .adapter(slack)
        .on_new_mention(echo)
        .on_subscribed_message(echo)
        .build()
}
```

Your host passes the raw request to `receive`, accepts the work and returns the
provider response. Call `dispatch` to run the handler. The host owns authorization,
persistence and recovery.

## Available adapters

Alpha.8 includes Slack, WhatsApp, Discord, Web and AgentMail. For GitHub or
Linear, use the published alpha.7 adapters with core alpha.8. Teams and X are source-only.

[Agent integration skill](https://docs.rs/crate/channelkit/0.1.0-alpha.8/source/skills/channelkit/SKILL.md)
is included in the package with its references; no maintainer checkout is required.

## Sources of inspiration

[AgentChat](https://github.com/BerriAI/agentchat) and [Chat SDK](https://chat-sdk.dev/)
inform the channel/thread/handler model. [Everruns](https://github.com/everruns/everruns) is the intended first adopter.
See the packaged guide for integration contracts and limitations.

The current source tree includes typed chart blocks, Unicode summaries
and portable ChartSpec v1 plots shared with Tuika.
See [getting started](docs/getting-started.md). Existing `BarChart` documents
keep their original wire shape.
