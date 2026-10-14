---
name: channelkit
description: Integrate Channelkit into a Rust application using Slack or WhatsApp. Use when adding Channelkit adapters, handlers, webhook routes, agent replies, or tests of an existing Channelkit integration.
---
# Channelkit integration

Work in the consuming application's project. Inspect its `Cargo.toml`, `Cargo.lock`,
existing Channelkit integration, and contributor instructions. Use its resolved crate
versions and normal build/test workflow. This skill works independently of a Channelkit
source checkout, maintainer tools, and maintainer secrets.

Read the resolved crates' bundled guides/Rustdoc before choosing APIs. When adding a
dependency, verify that the requested version or source revision exists; do not assume
a crates.io release. Add only the provider crates the application needs. See
[Rust and provider integration](references/rust.md) for documentation discovery,
composition, and provider configuration.

Channelkit is a library with no service, DB, migrations, or durable worker. The host
owns HTTP routes/acknowledgement, agents, permissions, persistence, and recovery.
Choose `Channels` for in-process handlers or `Adapter` directly when a host already
owns dispatch. Parsing an Ingress does not acknowledge or accept durable work.

Use `.data(...)` before registering typed handlers. State hooks are optional; memory defaults
are bounded/transient. Preserve provider/installation identity. Thread subscriptions
follow message routing; reactions/actions/statuses are separate. Feedback is not approval.
Use explicit Content and capabilities; return Unsupported honestly. Unknown/partial send
acceptance must not be blindly retried. Credentials never enter model input or diagnostics.

Only Slack and WhatsApp are official providers. Telegram and other Russian messaging
channels are excluded from official adapters, dependencies, examples, and recommendations.

Implement the smallest integration in the host and compile it there. For tests and live
verification, read [consumer verification](references/testing.md). Use the application's
own secret configuration and designated live recipients/channels with user authorization;
this skill does not authorize messaging others. Report whether evidence is local,
simulated HTTP, API acceptance, remote readback, or provider-origin inbound traffic.
