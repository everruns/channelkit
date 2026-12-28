# Channelkit documentation

![Choose from nine integrations and build a handler with the guides and demos.](visuals/docs.svg)

Build messaging into an existing application. Channelkit handles provider protocols.
Your application decides who can act, where work runs and what survives a restart.

[Start with Rust](../crates/channelkit/docs/getting-started.md) · [Python](../bindings/python/README.md) · [Node.js and TypeScript](../bindings/node/README.md) · [Rust API](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/)

## Choose a channel

| Guide | Start here if you want to… | Rust release |
| --- | --- | --- |
| [Slack](slack.md) | Reply to mentions, update Block Kit cards or stream in a DM thread | alpha.8 |
| [WhatsApp](whatsapp.md) | Receive business messages and send approved templates | alpha.8 |
| [Discord](discord.md) | Handle slash commands, components and Gateway events | alpha.8 |
| [Microsoft Teams](teams.md) | Verify Bot Connector activities and send Adaptive Cards | Source only |
| [GitHub](github.md) | Join an issue discussion or reply to a code review | alpha.7 |
| [Linear](linear.md) | Post issue comments or request input in an Agent Session | alpha.7 |
| [X](x.md) | Keep public replies and direct messages separate | Source only |
| [Web](web.md) | Stream an answer to a browser with AI SDK or AG-UI | alpha.8 |
| [AgentMail](agentmail.md) | Route incoming email, inspect previews and reply in a thread | alpha.8 |

Use core alpha.8 with the published adapter versions above. Python and Node.js currently cover Slack and WhatsApp.

## Try a local example

Run these commands from the repository root. They use synthetic data and require no provider accounts.

| Example | Command |
| --- | --- |
| [Compare a custom view, Slack JSON and Markdown](ui.md) | `just ui` then open `target/channelkit-ui.html` |
| [Follow a Slack thread and reply to a WhatsApp DM](../examples/echo/src/main.rs) | `cargo run --locked -p channelkit-echo -- --offline` |
| [Tour five chat APIs, email and Web streaming](../examples/providers/README.md) | `cargo run --locked -p channelkit-providers -- --offline` |
| [Pause for human approval](hitl.md) | `cargo run --locked -p channelkit-hitl -- demo` |
| [Restart an HTTP receiver with SQLite](webhook-service.md) | `cargo run --locked -p channelkit-webhook-service -- demo` |

Run `just example` for the complete terminal tour. The echo demo replays each
event to prove that duplicate delivery creates no extra replies in one process.
The two approval examples show what survives when that process exits.

## Connect your application

1. [Choose an integration path](embedding.md) for an existing host or a new handler.
2. [Check trust boundaries](security.md) before accepting a webhook or authorizing an action.
3. [Review verification status](../knowledge/operations/status.md) for provider evidence and open limitations.

Maintainers can find the [development setup](../CONTRIBUTING.md) and [live test procedures](live-testing.md) separately.
