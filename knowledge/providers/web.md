---
type: Provider
title: Web contracts
---
# Web contracts

**Browser identity, destination ownership and SSE.** See the [Web guide](../../docs/web.md) for setup and examples.

Derive identity from the host session and verify the requested conversation. Test cross-user access, invalid roles, backpressure and partial stream failure. Sink tests do not prove browser reconnection.

Direct `Web::stream` preserves chunks. The default contextual `stream_reply`
buffers before posting. The [tour](../../examples/providers/src/main.rs) uses the
direct path. Structured UI blocks remain in the host when Web sends fallback text.

Run `cargo test -p channelkit-web` for local contracts. See
[verification status](../operations/status.md) and [trust boundaries](../security/threat-model.md).

## Generated UI

Use `with_ui()` only with a client that understands structured data events. Keep actor authentication and snapshot revision checks in the host. See the [rendering matrix](../../docs/ui.md).

The [chart gallery](../../docs/charts.md) uses validated chart data parts.
Filtering and inspecting a point stay local. Updating the same data part
replaces the complete chart and resets client filters.

Web also carries [ChartSpec v1](../foundations/charts.md) in a `plot` block.
The client draws validated samples locally and preserves raw values when the
legend hides a series. Hosts must deploy a compatible renderer first.
