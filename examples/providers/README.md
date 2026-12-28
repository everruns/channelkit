# Provider tour

![Synthetic events exercise adapter replies and Web streaming.](../../docs/visuals/providers.svg)

Try seven integrations without credentials. Inspect scoped chat receipts, route an email and stream two updates to a browser sink.

## Run the tour

```sh
cargo run --locked -p channelkit-providers -- --offline
```

## What the tour exercises

| Transport | Guides |
| --- | --- |
| Simulated requests | [Discord](../../docs/discord.md), [Teams](../../docs/teams.md), [GitHub](../../docs/github.md), [Linear](../../docs/linear.md), [X](../../docs/x.md) |
| [Route two summaries and read one body](src/inbox.rs) | [AgentMail](../../docs/agentmail.md) |
| Authenticated input and SSE | [Web](../../docs/web.md) |

[Follow the tour in Rust](src/main.rs). It makes no external requests.

1. Compare GitHub’s `issue:12` with X’s `dm:2`. The example checks every simulated receipt against its destination.
2. AgentMail fetches the billing message and leaves the other email unread by the demo. Plus addressing selects a queue without granting access.
3. Web rejects a missing session, accepts the synthetic session and emits two `text-delta` frames. The host ends the stream with `[DONE]`.

For Slack and WhatsApp, [try the echo and approval examples](../../docs/README.md#try-a-local-example).

Real loopback HTTP and cryptographic ingress tests live in each adapter's contract suite.

## Live accounts

For a designated-account API-acceptance smoke, see [live prerequisites](../../docs/live-testing.md).
Use `--live discord|teams|github|linear|x` only after configuring its explicit opt-in
and test destination. The command prints the operations actually completed; it never
silently skips a missing credential or treats an uncertain send as a safe retry.

See [all provider guides](../../docs/README.md) for native limits and host ownership.
