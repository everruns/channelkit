use super::*;
pub(super) fn render(ui: &Ui) -> Result<Value> {
    let mut rows = Vec::new();
    let mut embeds = Vec::new();
    let mut description = String::new();
    for block in &ui.blocks {
        match block {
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
    if rows.len() > 5 || description.chars().count() > 4096 {
        return Err(Error::InvalidInput("Discord UI bounds"));
    }
    if !description.is_empty() {
        embeds.push(json!({"description":description}))
    }
    Ok(json!({"embeds":embeds,"components":rows,"content":""}))
}

#[cfg(test)]
mod tests {
    use super::*;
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
