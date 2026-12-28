# Provider tour

Run the tour from the source checkout without provider credentials.

```sh
cargo run -p channelkit-providers -- --offline
```

## What the tour exercises

| Transport | Guides |
| --- | --- |
| Simulated requests | [Discord](../../docs/discord.md), [Teams](../../docs/teams.md), [GitHub](../../docs/github.md), [Linear](../../docs/linear.md), [X](../../docs/x.md) |
| Authenticated input and SSE | [Web](../../docs/web.md) |

The five external adapters use a simulated HTTP transport with synthetic credentials;
Web exercises authenticated synthetic user input through Channels dispatch to AI SDK
SSE output. This makes no external requests and proves no live-provider connection.
Real loopback HTTP and cryptographic ingress tests live in each adapter's contract suite.

## Live accounts

For a designated-account API-acceptance smoke, see [live prerequisites](../../docs/live-testing.md).
Use `--live discord|teams|github|linear|x` only after configuring its explicit opt-in
and test destination. The command prints the operations actually completed; it never
silently skips a missing credential or treats an uncertain send as a safe retry.

See [all provider guides](../../docs/README.md) for native limits and host ownership.
