use super::*;
pub(super) fn render(ui: &Ui) -> Result<Value> {
    let mut body = Vec::new();
    let mut inputs = false;
    for block in &ui.blocks {
        let element = match block {
            UiBlock::Actions(buttons) => {
                if buttons.len() > 6
                    || buttons
                        .iter()
                        .any(|b| b.confirm.is_some() || b.value.is_some())
                {
                    return Err(Error::Unsupported("Teams button options"));
                }
                let actions = buttons
                    .iter()
                    .map(|button| {
                        if let Some(url) = &button.url {
                            json!({"type":"Action.OpenUrl","title":button.label,"url":url})
                        } else {
                            json!({
                                "type":"Action.Submit", "title":button.label,
                                "associatedInputs":"none","data":{"action_id":button.id}
                            })
                        }
                    })
                    .collect::<Vec<_>>();
                json!({"type":"ActionSet","actions":actions})
            }
            UiBlock::Heading(text) => {
                json!({"type":"TextBlock","weight":"Bolder","size":"Large","text":text,"wrap":true})
            }
            UiBlock::Fields(fields) => {
                json!({"type":"FactSet","facts":fields.iter().map(|f|json!({"title":f.label,"value":f.value})).collect::<Vec<_>>()})
            }
            UiBlock::Image { url, alt } => json!({"type":"Image","url":url,"altText":alt}),
            UiBlock::Form {
                id,
                inputs: fields,
                submit,
            } if !inputs => {
                inputs = true;
                for field in fields {
                    let kind = match field.kind {
                        InputKind::Text => "Input.Text",
                        InputKind::Number => "Input.Number",
                        InputKind::Date => "Input.Date",
                        InputKind::Time => "Input.Time",
                        InputKind::Checkbox => "Input.Toggle",
                    };
                    let mut input = json!({"id":field.id,"isRequired":field.required,"type":kind});
                    let caption = if field.kind == InputKind::Checkbox {
                        "title"
                    } else {
                        "label"
                    };
                    input[caption] = json!(field.label);
                    body.push(input);
                }
                submit_button(id, submit, "form")
            }
            UiBlock::Select {
                id,
                label,
                options,
                multiple,
            } if !inputs => {
                inputs = true;
                let choices = options
                    .iter()
                    .map(|o| json!({"title":o.label,"value":o.id}))
                    .collect::<Vec<_>>();
                body.push(json!({
                    "type":"Input.ChoiceSet","isMultiSelect":multiple,"label":label,
                    "id":"choice","isRequired":true,"choices":choices
                }));
                submit_button(id, label, if *multiple { "multi" } else { "single" })
            }
            UiBlock::Form { .. } | UiBlock::Select { .. } => {
                return Err(Error::Unsupported("multiple Teams input groups"));
            }
            _ => json!({"type":"TextBlock","text":block.markdown(),"wrap":true}),
        };
        body.push(element);
    }
    let payload = json!({"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","content":{"type":"AdaptiveCard","version":"1.4","body":body}}]});
    if payload.to_string().len() > 28000 {
        return Err(Error::Capacity("Teams UI"));
    }
    Ok(payload)
}
fn submit_button(id: &str, label: &str, kind: &str) -> Value {
    json!({"type":"ActionSet","actions":[{"type":"Action.Submit","title":label,"data":{"action_id":id,"ck_kind":kind}}]})
}
pub(super) fn selection(value: &Value, id: &str) -> Result<String> {
    let data = if value["action_id"].is_string() {
        value
    } else {
        &value["action"]["data"]
    };
    match data["ck_kind"].as_str() {
        Some("form") => {
            let mut fields = std::collections::BTreeMap::new();
            for (k, v) in data.as_object().ok_or(Error::InvalidInput("Teams form"))? {
                if !matches!(k.as_str(), "ck_kind" | "action_id") {
                    fields.insert(
                        k,
                        match v {
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            _ => return Err(Error::InvalidInput("Teams input")),
                        },
                    );
                }
            }
            Ok(json!(fields).to_string())
        }
        Some("multi") => Ok(json!(
            provider::required(data, "choice")?
                .split(',')
                .collect::<Vec<_>>()
        )
        .to_string()),
        Some("single") => Ok(provider::required(data, "choice")?.into()),
        _ => Ok(id.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptive_card_inputs_and_return_values() {
        let ui = Ui::builder()
            .heading("Deploy")
            .block(UiBlock::Form {
                id: "save".into(),
                submit: "Save".into(),
                inputs: vec![UiInput {
                    id: "number".into(),
                    label: "Count".into(),
                    kind: InputKind::Number,
                    required: true,
                }],
            })
            .actions([UiButton::new("cancel", "Cancel")])
            .build()
            .unwrap();
        let body = &render(&ui).unwrap()["attachments"][0]["content"]["body"];
        assert_eq!(body[1]["type"], "Input.Number");
        let mut data = body[2]["actions"][0]["data"].clone();
        data["number"] = json!(3);
        assert_eq!(selection(&data, "save").unwrap(), r#"{"number":"3"}"#);
        assert_eq!(body[3]["actions"][0]["associatedInputs"], "none");
        let select = UiBlock::Select {
            id: "pick".into(),
            label: "Choose".into(),
            multiple: true,
            options: vec![Button::new("a", "A"), Button::new("b", "B")],
        };
        let mut data =
            render(&Ui::new(vec![select]).unwrap()).unwrap()["attachments"][0]["content"]["body"]
                [1]["actions"][0]["data"]
                .clone();
        data["choice"] = json!("a,b");
        assert_eq!(selection(&data, "pick").unwrap(), r#"["a","b"]"#);
    }
}
