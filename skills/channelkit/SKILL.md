---
name: channelkit
description: Build or integrate Rust messaging with Channelkit Channels, Slack and WhatsApp adapters, subscriptions, reactions, cards, and agent output; use for this library rather than general chat app development.
---
# Channelkit integration

Use the real Rust API and smallest runnable example. Read local canonical guides or
versioned official docs before assuming an API or package is released. The workspace
is currently unpublished. Start with `cargo run -p channelkit-echo -- --offline`.

Channelkit is a library with no service, DB, migrations, or durable worker. The host
owns HTTP routes/acknowledgement, agents, permissions, persistence, and recovery.
Choose `Channels` for in-process handlers or `Adapter` directly when a host already
owns dispatch. Parsing an Ingress does not acknowledge or accept durable work.

Use `.data` before registering typed handlers. State hooks are optional; memory defaults
are bounded/transient. Preserve provider/installation identity. Thread subscriptions
follow message routing; reactions/actions/statuses are separate. Feedback is not approval.
Use explicit Content and capabilities; return Unsupported honestly. Unknown/partial send
acceptance must not be blindly retried. Credentials never enter model input or diagnostics.

Only Slack and WhatsApp are official providers. Telegram and other Russian messaging
channels are excluded from official adapters, dependencies, examples, and recommendations.

For provider setup and operations read [Rust/provider references](references/rust.md).
For test evidence and secrets read [verification](references/testing.md). Use only designated
live recipients/channels with user authorization; do not infer permission to message others.
Report exactly whether evidence is local, simulated HTTP, API acceptance, remote readback,
or provider-origin inbound traffic. Missing prerequisites fail live gates.
