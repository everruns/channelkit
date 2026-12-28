# Provider tour

![Synthetic events exercise adapter replies and Web streaming.](../../docs/visuals/providers.svg)

Exercise six adapters without credentials. Five use simulated HTTP and Web streams to a local sink.

## Run the tour

```sh
cargo run -p channelkit-providers -- --offline
```

## What the tour exercises

| Transport | Guides |
| --- | --- |
| Simulated requests | [Discord](../../docs/discord.md), [Teams](../../docs/teams.md), [GitHub](../../docs/github.md), [Linear](../../docs/linear.md), [X](../../docs/x.md) |
| Authenticated input and SSE | [Web](../../docs/web.md) |

The tour makes no external requests. Web passes authenticated synthetic input through `Channels` and produces AI SDK events.
Real loopback HTTP and cryptographic ingress tests live in each adapter's contract suite.

## Live accounts

For a designated-account API-acceptance smoke, see [live prerequisites](../../docs/live-testing.md).
Use `--live discord|teams|github|linear|x` only after configuring its explicit opt-in
and test destination. The command prints the operations actually completed; it never
silently skips a missing credential or treats an uncertain send as a safe retry.

See [all provider guides](../../docs/README.md) for native limits and host ownership.
