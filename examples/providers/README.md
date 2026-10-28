# Provider tour

Run `cargo run -p channelkit-providers -- --offline` from the source checkout.
The five external adapters use a simulated HTTP transport with synthetic credentials;
Web exercises authenticated synthetic user input through Channels dispatch to AI SDK
SSE output. This makes no external requests and proves no live-provider connection.
Real loopback HTTP and cryptographic ingress tests live in each adapter's contract suite.

For a designated-account API-acceptance smoke, see [live prerequisites](../../docs/live-testing.md).
Use `--live discord|teams|github|linear|x` only after configuring its explicit opt-in
and test destination. The command prints the operations actually completed; it never
silently skips a missing credential or treats an uncertain send as a safe retry.

See [all provider guides](../../README.md#providers) for native limits and host ownership.
