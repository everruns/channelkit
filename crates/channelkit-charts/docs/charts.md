# Static charts and delivery

The optional source-tree crate consumes a validated `channelkit::Chart`.
The core, bindings and Web adapter do not depend on the graphics stack.
SVG is generated from typed data. PNG uses resvg with no browser, external
resources, host scripts or network requests. Choose RGB colors with `Theme`.

```rust
use channelkit::{Chart, ChartFormat, ChartKind, Provider};
use channelkit_charts::{Delivery, Renderer, Theme, svg};
# fn main() -> channelkit::Result<()> {
let chart = Chart::new(ChartKind::Line, "Response time", ["08:00", "09:00", "10:00"])
    .series("Median", [42, 38, 40])
    .series("P95", [91, 120, 97])
    .format(ChartFormat::Unit { unit: "ms".into() })
    .threshold(100.);
let vector = svg(&chart, Theme::LIGHT)?;
let renderer = Renderer::system()?;
let png = renderer.png(&chart, Theme::DARK, 2)?;
let message = renderer.prepare(Provider::Teams, &chart, Theme::LIGHT,
    Some("https://example.org/reports/latency.png"))?;
assert!(matches!(message, Delivery::Message(_)));
# Ok(()) }
```

PNG scale 1 yields 960 × 540 and scale 2 yields 1920 × 1080. Other scales
fail. Load system fonts once per renderer, or use `Renderer::with_font` with
trusted font bytes. Missing fonts produce an error. Font coverage depends
on the chosen face. Visual tick labels and legends may be shortened, so
retain the full data table where exact labels or numbers matter.

## Host integration

`prepare` produces data without sending anything. The optional URL is an
already hosted PNG supplied by the application. Authorize its origin, audience
and lifetime before use. URL validation enforces credential-free HTTPS only.
Treat chart text as untrusted when Markdown or mention parsing is enabled.

| Destination | Prepared result |
| --- | --- |
| Structured Web | Chart block for a client implementing the chart renderer |
| Slack | Hosted image with summary, or upload bytes if no URL is supplied |
| Discord and Teams | Hosted image with summary, or text without a URL |
| WhatsApp | PNG bytes for media upload |
| GitHub and Linear | Full Markdown table with optional hosted image |
| AgentMail | Plain text and escaped HTML table with optional hosted image |
| X | Title and link if supplied, otherwise a Unicode summary |

Check provider-specific message limits and authorization before sending.
Send `Delivery::Message` through the appropriate adapter. For email supply
a host-authorized envelope. For an upload, authorize the destination first,
retain accepted IDs and reconcile uncertain results before taking further action.

```rust,no_run
use channelkit::{ConversationKey, Result, Adapter};
use channelkit_charts::Delivery;
use channelkit_slack::{Slack, SlackUploadOptions};

async fn upload(slack: &Slack, target: &ConversationKey, delivery: Delivery) -> Result<()> {
    if let Delivery::Upload { png, description } = delivery {
        slack.check_scope(target)?;
        let options = SlackUploadOptions {
            initial_comment: Some(description),
            ..Default::default()
        };
        let file = slack.upload_with_options(target, "report.png", &png, &options).await?;
        // Persist file.id using the host's checkpoint mechanism.
    }
    Ok(())
}
```

```rust,no_run
use channelkit::{Adapter, ConversationKey, Receipt, Result};
use channelkit_whatsapp::WhatsApp;

async fn image(wa: &WhatsApp, target: &ConversationKey, png: &[u8]) -> Result<Receipt> {
    wa.check_scope(target)?;
    // The host checks consent and the current reply window first.
    let id = wa.upload("report.png", "image/png", png).await?;
    // Checkpoint the media ID before sending.
    wa.send_media(target, "image", &id, None).await
}
```

## Portable plots

`svg_spec(&spec, theme)` and `renderer.png_spec(&spec, theme, scale)` accept
`channelkit::ChartSpec`. Both validate first. Use `spec.summary()` as the
accessible text alternative. The host selects the upload or hosting path.
`Renderer::prepare` continues to accept classic charts.
