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
