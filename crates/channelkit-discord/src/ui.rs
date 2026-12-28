use super::*;
pub(super) fn render(ui: &Ui) -> Result<Value> {
    let mut rows = Vec::new();
    let mut embeds = Vec::new();
    let mut description = String::new();
    let mut image_text = 0;
    for block in &ui.blocks {
        match block {
            UiBlock::Image { url, alt } => {
                if embeds.len() >= 10 || url.len() > 2048 || alt.chars().count() > 256 {
                    return Err(Error::InvalidInput("Discord image bounds"));
                }
                // Discord embeds only accept the image URL. Keep the alternative visible.
                image_text += alt.chars().count();
                embeds.push(json!({"title":alt,"image":{"url":url}}));
            }
            UiBlock::Actions(buttons) => {
                for chunk in buttons.chunks(5) {
                    let mut elements = Vec::new();
                    for b in chunk {
                        if b.value.is_some() || b.confirm.is_some() {
                            return Err(Error::Unsupported("Discord button value or confirmation"));
                        }
                        if b.id.chars().count() > 100
                            || b.label.chars().count() > 80
                            || b.url.as_ref().is_some_and(|u| u.len() > 512)
                        {
                            return Err(Error::InvalidInput("Discord button bounds"));
                        }
                        let element = if let Some(url) = &b.url {
                            json!({"type":2,"style":5,"url":url,"label":b.label})
                        } else {
                            let style = if b.primary { 1 } else { 2 };
                            json!({"type":2,"style":style,"custom_id":b.id,"label":b.label})
                        };
                        elements.push(element);
                    }
                    rows.push(json!({"type":1,"components":elements}));
                }
            }
            UiBlock::Select {
                id,
                label,
                options,
                multiple,
            } => {
                if options.len() > 25
                    || label.chars().count() > 150
                    || options.iter().any(|o| o.label.chars().count() > 100)
                {
                    return Err(Error::InvalidInput("Discord select bounds"));
                }
                let entries = options
                    .iter()
                    .map(|o| json!({"label":o.label,"value":o.id}))
                    .collect::<Vec<_>>();
                let max_values = if *multiple { options.len() } else { 1 };
                rows.push(json!({"type":1,"components":[{
                    "type":3,"custom_id":id,"placeholder":label,"options":entries,
                    "min_values":1,"max_values":max_values
                }]}));
            }
            UiBlock::Form { .. } => return Err(Error::Unsupported("Discord message form")),
            _ => {
                if !description.is_empty() {
                    description.push_str("\n\n")
                }
                description.push_str(&block.markdown());
            }
        }
    }
    let length = description.chars().count();
    if rows.len() > 5
        || length > 4096
        || length + image_text > 6000
        || (embeds.len() == 10 && !description.is_empty())
    {
        return Err(Error::InvalidInput("Discord UI bounds"));
    }
    if !description.is_empty() {
        embeds.insert(0, json!({"description":description}))
    }
    Ok(json!({"embeds":embeds,"components":rows,"content":""}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_chart_keeps_visible_description_and_native_buttons() {
        let image = UiBlock::Image {
            url: "https://example.org/chart.png".into(),
            alt: "Revenue".into(),
        };
        let ui = Ui::builder()
            .block(image.clone())
            .text("Net change +3%")
            .actions([UiButton::new("details", "Details")])
            .build()
            .unwrap();
        let value = payload(Content::Ui(ui)).unwrap();
        assert_eq!(
            value["embeds"][1]["image"]["url"],
            "https://example.org/chart.png"
        );
        assert_eq!(value["embeds"][1]["title"], "Revenue");
        assert_eq!(
            value["components"][0]["components"][0]["custom_id"],
            "details"
        );
        assert!(render(&Ui::new(vec![image; 11]).unwrap()).is_err());
    }
    #[test]
    fn embed_and_component_rows() {
        let mut ui = Ui::builder()
            .heading("Release")
            .actions([UiButton::primary("ship", "Ship")])
            .block(UiBlock::Select {
                id: "pick".into(),
                label: "Choose".into(),
                multiple: true,
                options: vec![Button::new("a", "A"), Button::new("b", "B")],
            })
            .build()
            .unwrap();
        let value = payload(Content::Ui(ui.clone())).unwrap();
        assert_eq!(value["embeds"][0]["description"], "**Release**");
        assert_eq!(value["components"][0]["components"][0]["custom_id"], "ship");
        assert_eq!(value["components"][1]["components"][0]["max_values"], 2);
        assert_eq!(value["allowed_mentions"]["parse"], json!([]));
        ui.blocks.push(UiBlock::Actions(vec![UiButton {
            confirm: Some("Sure?".into()),
            ..UiButton::new("confirm", "Confirm")
        }]));
        assert!(render(&ui).is_err());
    }
}
