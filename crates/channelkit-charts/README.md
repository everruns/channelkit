# Channelkit charts

Optional source-tree Rust renderer for line, area, grouped and stacked bar,
donut, sparkline and gauge charts. See the [guide](docs/charts.md) for image
generation, hosting and adapter handoff. This crate is unpublished.

Run `just charts` at the workspace root for a standalone Web dashboard and
light and dark SVG and PNG files in `target/charts`.

Use `svg_spec` or `Renderer::png_spec` for portable ChartSpec v1 documents shared with Tuika.
