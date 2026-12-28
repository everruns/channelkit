# Charts in Channelkit

Run `just charts`, then open `target/charts/index.html`. The offline dashboard
has ten charts, a theme switch and simulated updates. It also generates
light and dark SVG and PNG files in the same folder. On the documentation
site, choose **Interactive chart gallery**. The sample uses [this versioned
document](../crates/channelkit-web/examples/charts.json).

## Share a plot with Tuika

Use a `plot` block when the same data should drive a chat message and a
[Tuika terminal chart](https://github.com/everruns/tuika/blob/main/docs/charts.md).
The value inside `plot` is a standalone ChartSpec v1 document. Both projects
accept the following JSON through `ChartSpec::parse`.

```json
{
  "version": "1",
  "title": "Latency",
  "x": {"type": "numeric", "values": [0, 1, 4]},
  "y": {"title": "Response time", "unit": "ms", "domain": [0, 100]},
  "series": [
    {"type": "band", "name": "Range", "lower": [5, 10, 8], "values": [30, 40, 50]},
    {"type": "line", "name": "Median", "values": [15, 25, 32], "markers": true}
  ],
  "references": [{"axis": "y", "label": "SLO", "value": 60, "dashed": true}]
}
```

Use `ChartSpec::schema()` for model generation. Bound input bytes before parsing.
Call `validate()` after edits because structural JSON Schema cannot check all
relationships. Use `Ui::builder().plot(spec).build()` or a document node with
`block.plot`. Replace the node through `UiDocument::patch` and `UiPatch::Replace`.
Text fallbacks preserve raw samples, units, both band edges and references.
The complete UI still has to fit the channel's message limits.

- Choose strictly increasing numeric positions or `{"type":"category","labels":["A","B"]}`.
  Use 1–64 positions and 1–6 uniquely named series of matching length.
  The title, labels and numeric limits below apply to portable plots too.
- Mix `bar`, `scatter`, `line`, `step`, `area` and `band`. Connected marks require
  at least two samples. Bands require a lower edge at or below every upper value.
  Lines and steps support `markers` and `dashed`. Use up to four labeled x or y
  references. Category positions start at zero. A y domain must contain the
  plotted geometry and y references. Automatic domains include zero.
- Use `orientation: "horizontal"` only with bars. The default is vertical.
  The default `stack` is `none`. Use `normal` for signed running totals or
  `percent` for nonnegative shares of a total at each position. Stack only
  bars together or areas together. A zero total plots at zero. Percent stacks
  supply their own unit and include 0–100 in the domain.
- Use `donut`, `gauge` and `sparkline` individually with categories and the
  classic sample limits below. Omit references, y titles and explicit domains.
  A gauge has an implicit percent unit.

`renderPlot(parent, spec)` accepts validated input in Web. Use `svg_spec` and
`Renderer::png_spec` for files. The host owns delivery of these files.
See the [shared cases](../crates/channelkit/src/chart_cases.json) for examples.

## Choose the classic data shape

Use one `chart` block per plot. Labels are ordered categories. The renderer
spaces them evenly, including date labels. Each series has one finite number
per label. Chart titles are limited to 100 characters, labels and series names
to 40 characters. Labels and series names must each be unique. A chart accepts
up to 64 labels and six series. Nonzero magnitudes must be between 1e-12 and
1e12 inclusive. No data is fetched from model-specified URLs.

| Type | Data | Interpretation |
| --- | --- | --- |
| `line` | Two or more labels | Compare trends |
| `area` | Two or more labels | Overlapping fills to zero |
| `bar` | One or more labels | Grouped positive or negative values |
| `stacked_bar` | One or more labels | Stack positive and negative values separately |
| `donut` | One series, one to eight slices | Nonnegative shares with a positive total |
| `sparkline` | One series, at least two points | Trend without axes |
| `gauge` | One series and one label | Percentage from 0 to 100 |

```json
{
  "version": "1",
  "blocks": [{
    "id": "revenue",
    "block": {"chart": {
      "type": "line",
      "title": "Weekly revenue",
      "labels": ["Mon", "Tue", "Wed"],
      "series": [{"name": "Net", "values": [12000, 18500, 24000]}],
      "format": {"type": "currency", "currency": "USD"},
      "threshold": 20000
    }}
  }]
}
```

`format` defaults to `{"type":"number"}`. Other formats include
`{"type":"percent"}` (75 means 75%), `{"type":"unit","unit":"ms"}`
and three uppercase letters for currency. A gauge accepts number or percent.
Reference lines are available for line, area, bar and stacked bar charts.
The renderer does no exchange-rate conversion or date parsing.

## Generate, validate and update

Use `UiDocument::schema_for(provider)` for generation and
`UiDocument::parse` for validation. Keep data provenance, authorization,
external image URLs and all destinations under host control. The Rust model,
Python `ui` and Node `ui` accept the same document. Replacing a chart in a
host snapshot looks like this:

```rust
use channelkit::{Chart, ChartKind, Ui, UiDocument};

fn refresh(snapshot: &mut UiDocument, expected: u32) -> channelkit::Result<Ui> {
    let next = Chart::new(ChartKind::Line, "Weekly revenue", ["Mon", "Tue", "Wed"])
        .series("Net", [12000, 18500, 24900])
        .format(channelkit::ChartFormat::Currency {currency: "USD".into()})
        .threshold(20000.);
    snapshot.update_chart(expected, "revenue", next)
}
```

Store the new revision with a compare-and-set operation. Update the same
[Web data part](web.md) or edit a supported provider message. Image replacement
requires the host to rerender and manage the asset. The library schedules no
updates and performs no automatic retries.

## Select a rendering

- For interactive plots, use `Web::with_ui()` and the [DOM renderer](../crates/channelkit-web/src/ui.mjs).
  Use Tab to inspect points and select legend buttons to filter series.
- For PNG, SVG, hosted images, media upload bytes or email, use the optional
  [static renderer](../crates/channelkit-charts/docs/charts.md). Its source-tree
  package is outside the published alpha release set.
- For text, `Chart::summary()` shows independently scaled Unicode trends with
  first and last values. Use `Chart::markdown_table()` for all samples.

## Migration

Existing `chart` JSON remains valid. Handle `UiBlock::Plot` in exhaustive Rust
matches and upgrade Web clients before emitting it. `ChartSpec::try_from(&chart)`
maps a threshold to a dashed y reference and currency codes to unit suffixes.
It rejects classic stacked bars with both signs at one position because their
separate positive and negative baselines would change the result.

Keep existing `bar_chart` blocks and `Ui::builder().bar_chart(...)` for the
original count meter. Handle `UiBlock::Chart` in exhaustive matches and opt
in to new chart documents only after deploying a compatible client.
