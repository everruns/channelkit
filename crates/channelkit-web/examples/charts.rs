//! A self-contained Web chart dashboard, using the same validated data as the static gallery.
fn main() -> channelkit::Result<()> {
    let ui = channelkit::UiDocument::parse(include_str!("charts.json"))?.render()?;
    let payload = serde_json::json!(ui).to_string().replace('<', "\\u003c");
    print!(
        "{}",
        include_str!("charts.html")
            .replace("{{renderer}}", include_str!("../src/ui.mjs"))
            .replace("{{charts}}", &payload)
    );
    Ok(())
}
