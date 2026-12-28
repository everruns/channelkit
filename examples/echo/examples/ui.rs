//! Build one release report and inspect the adapter payload without a network call.
use channelkit::{Align, Result, Ui, UiBlock, UiButton, UiColumn, UiField, UiTable};
use channelkit_slack::ui_payloads;
use serde_json::json;

fn report() -> Result<Ui> {
    let field = |label: &str, value: &str| UiField {
        label: label.into(),
        value: value.into(),
    };
    let action = |id: &str, label: &str, primary| UiButton {
        id: id.into(),
        label: label.into(),
        value: Some("release-42".into()),
        url: None,
        primary,
        confirm: if primary {
            Some("Approve release 42 for staging?".into())
        } else {
            None
        },
    };
    Ui::new(vec![
        UiBlock::Heading("Release 42".into()),
        UiBlock::Text("All three checks passed. Ready for staging?".into()),
        UiBlock::Fields(vec![
            field("Service", "Checkout"),
            field("Target", "Staging"),
        ]),
        UiBlock::Table(UiTable {
            columns: ["Check", "Result", "Duration"]
                .map(|title| UiColumn {
                    title: title.into(),
                    align: if title == "Duration" {
                        Align::Right
                    } else {
                        Align::Left
                    },
                })
                .into(),
            rows: [
                ("Unit tests", "24 s"),
                ("Integration tests", "1 min 12 s"),
                ("UI snapshots", "8 s"),
            ]
            .map(|(name, time)| vec![name.into(), "Passed".into(), time.into()])
            .into(),
        }),
        UiBlock::Context("Build #1842 · 3 checks · 1 min 44 s".into()),
        UiBlock::Actions(vec![
            action("approve", "Approve", true),
            action("hold", "Hold", false),
        ]),
    ])
}

// JSON in a script data block still needs protection from the HTML end tag.
fn page(ui: &Ui) -> Result<String> {
    let data = json!({"ui":ui, "slack":ui_payloads(ui)?});
    Ok(include_str!("ui.html").replace("{{report}}", &data.to_string().replace('<', "\\u003c")))
}

fn main() -> Result<()> {
    let ui = report()?;
    let payloads = ui_payloads(&ui)?;
    assert_eq!(
        payloads[0]["blocks"][5]["elements"][0]["action_id"],
        "approve"
    );
    match std::env::args().nth(1).as_deref() {
        Some("--html") => print!("{}", page(&ui)?),
        None => println!(
            "{}\n\nSlack → {} blocks, including a confirmation and two buttons.\nRun `just ui` for the interactive preview.",
            ui.fallback,
            payloads[0]["blocks"].as_array().unwrap().len()
        ),
        _ => {
            return Err(channelkit::Error::InvalidInput(
                "expected --html or no arguments",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_keeps_labels_but_no_action_values() {
        let ui = report().unwrap();
        assert!(ui.fallback.contains("**Approve** · **Hold**"));
        assert!(!ui.fallback.contains("release-42"));
        let payload = &ui_payloads(&ui).unwrap()[0];
        assert_eq!(payload["blocks"][3]["type"], "table");
        assert_eq!(
            payload["blocks"][5]["elements"][0]["confirm"]["text"]["text"],
            "Approve release 42 for staging?"
        );
    }

    #[test]
    fn guide_shows_the_current_markdown_fallback() {
        let quote = report()
            .unwrap()
            .fallback
            .lines()
            .map(|line| format!("> {line}").trim_end().to_owned())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(include_str!("../../../docs/ui.md").contains(&quote));
    }

    #[test]
    fn data_cannot_close_the_script_element() {
        let text = "</script><script>alert(1)</script>";
        let ui = Ui::new(vec![UiBlock::Text(text.into())]).unwrap();
        let html = page(&ui).unwrap();
        assert!(!html.contains(text));
        assert!(html.contains(r"\u003c/script>"));
        assert!(!html.contains("{{report}}"));
    }
}
