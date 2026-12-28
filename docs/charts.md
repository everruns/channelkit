# Charts in Channelkit

Run `just charts`, then open `target/charts/index.html`. The offline dashboard
has seven charts, a theme switch and simulated updates. It also generates
light and dark SVG and PNG files in the same folder. On the documentation
site, choose **Interactive chart gallery**. The sample uses [this versioned
document](../crates/channelkit-web/examples/charts.json).

## Choose the data shape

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

Keep existing `bar_chart` blocks and `Ui::builder().bar_chart(...)` for the
original count meter. Handle `UiBlock::Chart` in exhaustive matches and opt
in to new chart documents only after deploying a compatible client.
