//! Offline browser playground. No action leaves the page.
use channelkit::{Result, UiDocument};

fn main() -> Result<()> {
    let doc = UiDocument::parse(include_str!("deployment.json"))?;
    let data = serde_json::json!(doc.render()?)
        .to_string()
        .replace('<', "\\u003c");
    print!(
        "{}",
        include_str!("playground.html")
            .replace("{{renderer}}", include_str!("../src/ui.mjs"))
            .replace("{{ui}}", &data)
    );
    Ok(())
}
