---
type: Architecture
title: Chart rendering
---
# Chart rendering

The core owns bounded data, validation, compact Unicode summaries and Markdown
tables. This keeps graphics dependencies out of every chat adapter and binding.
The optional source-only `channelkit-charts` crate produces images and prepares
provider-specific content. It never interprets user SVG or initiates requests.
The host owns fonts, consent, asset visibility, upload receipts and recovery.

The [chart guide](../../docs/charts.md) describes migration and the
[static tests](../../crates/channelkit-charts/tests/render.rs) verify raster
dimensions, markup escaping and channel differences. These are local tests.
The [core tests](../../crates/channelkit/tests/charts.rs) cover malformed inputs
and atomic revision checks. See the [threat model](../security/threat-model.md).

## ChartSpec v1 and Tuika

The `plot` payload is the interchange boundary with
[Tuika's adaptive charts](https://github.com/everruns/tuika/blob/main/knowledge/specs/charts.md).
Each repository owns its parser and renderer so either can ship independently.
Keep the [Tuika definition](https://github.com/everruns/tuika/blob/main/crates/tuika-charts/src/chart_spec.rs)
and Channelkit's `chart_spec.rs` aligned. Update the [shared fixtures](../../crates/channelkit/src/chart_cases.json)
in both checkouts, run `just chart-parity ../tuika` here and run
`cargo test -p tuika-charts --features spec` there. The offline check compares
definitions and validation after removing Channelkit's schema annotations.
Normal CI runs each project's own fixtures without network access to its peer.

Version changes must preserve the meaning of existing data. Signed stacks use
Tuika's running total. Classic Channelkit charts retain their split baselines,
so conversion rejects diverging stacks. Styling, terminal capabilities, Web
controls, provider delivery and authorization stay local to each host.
