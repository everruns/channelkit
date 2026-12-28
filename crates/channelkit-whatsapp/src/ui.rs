use super::*;
pub(super) fn render(ui: &Ui) -> Result<Value> {
    let mut lines = Vec::new();
    let mut buttons = Vec::new();
    let mut list = None;
    for block in &ui.blocks {
        match block {
            UiBlock::Actions(actions) => {
                for b in actions {
                    if b.value.is_some() || b.confirm.is_some() {
                        return Err(Error::Unsupported("WhatsApp button value or confirmation"));
                    }
                    if let Some(url) = &b.url {
                        lines.push(format!("{}: {url}", b.label))
                    } else {
                        if b.label.chars().count() > 20 || b.id.trim() != b.id {
                            return Err(Error::InvalidInput("WhatsApp button bounds"));
                        }
                        buttons.push(json!({"type":"reply","reply":{"id":b.id,"title":b.label}}))
                    }
                }
            }
            UiBlock::Select {
                label,
                options,
                multiple: false,
                ..
            } if list.is_none() => {
                if label.chars().count() > 20
                    || options.len() > 10
                    || options.iter().any(|o| o.label.chars().count() > 24)
                {
                    return Err(Error::InvalidInput("WhatsApp list bounds"));
                }
                let rows = options
                    .iter()
                    .map(|o| json!({"id":o.id,"title":o.label}))
                    .collect::<Vec<_>>();
                list = Some(json!({"button":label,"sections":[{"rows":rows}]}));
                if ui.blocks.len() == 1 {
                    lines.push(label.clone())
                }
            }
            UiBlock::Form { .. } | UiBlock::Select { .. } => {
                return Err(Error::Unsupported("WhatsApp UI controls"));
            }
            _ => lines.push(block.markdown()),
        }
    }
    let body = lines.join("\n\n");
    if body.is_empty()
        || body.chars().count() > 1024
        || buttons.len() > 3
        || list.is_some() && !buttons.is_empty()
    {
        return Err(Error::InvalidInput("WhatsApp interactive UI bounds"));
    }
    let (kind, action) = match list {
        Some(action) => ("list", action),
        None => ("button", json!({"buttons":buttons})),
    };
    Ok(
        json!({"type":"interactive","interactive":{"type":kind,"body":{"text":body},"action":action}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reply_and_list_payloads() {
        let actions = UiBlock::Actions(vec![UiButton::new("approve", "Approve")]);
        let select = UiBlock::Select {
            id: "pick".into(),
            label: "Choose".into(),
            multiple: false,
            options: vec![Button::new("item", "Item")],
        };
        let ui = Ui::builder()
            .heading("Release")
            .block(actions.clone())
            .build()
            .unwrap();
        assert_eq!(
            render(&ui).unwrap()["interactive"]["action"]["buttons"][0]["reply"]["id"],
            "approve"
        );
        let list = Ui::new(vec![select.clone()]).unwrap();
        assert_eq!(
            render(&list).unwrap()["interactive"]["action"]["sections"][0]["rows"][0]["id"],
            "item"
        );
        assert!(render(&Ui::new(vec![select, actions]).unwrap()).is_err());
    }
}
