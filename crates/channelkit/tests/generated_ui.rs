use channelkit::*;
use serde_json::json;

fn event(provider: Provider, id: &str, value: &str) -> ActionEvent {
    ActionEvent {
        conversation: ConversationKey::new(provider, "installation", "channel", None).unwrap(),
        actor: User {
            id: "person".into(),
            display_name: None,
            is_bot: false,
        },
        message_id: Some("message".into()),
        id: id.into(),
        value: value.into(),
    }
}
#[test]
fn documents_and_atomic_revisions() {
    let schema = UiDocument::schema();
    assert_eq!(schema["properties"]["blocks"]["maxItems"], 100);
    let input = json!({"version":"1","blocks":[{"id":"build","block":{"progress":{"label":"Build","percent":10}}}]});
    let mut doc = UiDocument::parse(&input.to_string()).unwrap();
    let node = UiNode {
        id: "build".into(),
        block: UiBlock::Badge("Done".into()),
    };
    let original = doc.clone();
    assert!(doc.patch(0, vec![UiPatch::Append(node.clone())]).is_err());
    assert!(
        doc.patch(
            0,
            vec![
                UiPatch::Replace(node.clone()),
                UiPatch::Remove("missing".into())
            ]
        )
        .is_err()
    );
    assert_eq!(original, doc);
    let ui = doc.patch(0, vec![UiPatch::Replace(node.clone())]).unwrap();
    assert_eq!(ui.fallback, "**[Done]**");
    assert!(doc.patch(0, vec![UiPatch::Remove("build".into())]).is_err());
    doc.patch(
        1,
        vec![UiPatch::Remove("build".into()), UiPatch::Append(node)],
    )
    .unwrap();
    assert_eq!(doc.revision, 2);
    for bad in [
        json!({"version":"2","blocks":[]}),
        json!({"version":"1","blocks":[],"fallback":"forged"}),
        json!({"version":"1","blocks":[{"id":"bad name","block":"divider"}]}),
    ] {
        assert!(UiDocument::parse(&bad.to_string()).is_err())
    }
    assert!(UiDocument::parse(&" ".repeat(MAX_OUTPUT_BYTES + 1)).is_err());
}
#[test]
fn presentation_and_policy() {
    let ui = Ui::builder()
        .heading("Release")
        .text("Deployment")
        .metric("Tests", 5)
        .warning("Review")
        .divider()
        .steps(
            [
                StepState::Pending,
                StepState::Running,
                StepState::Complete,
                StepState::Failed,
            ]
            .into_iter()
            .map(|state| UiStep {
                label: "Test".into(),
                state,
            })
            .collect(),
        )
        .progress("Deploy", 75)
        .block(UiBlock::Code("x".into()))
        .block(UiBlock::List(vec!["one".into()]))
        .block(UiBlock::Quote("reply".into()))
        .actions([UiButton::primary("approve", "Approve")])
        .build()
        .unwrap();
    for part in [
        "**Tests:** 5",
        "75%",
        "✓ Test",
        "⚠ Review",
        "> reply",
        "- one",
        "**Approve**",
    ] {
        assert!(ui.fallback.contains(part))
    }
    assert!(ui.interactive());
    assert!(matches!(
        ui.submission(&event(Provider::Web, "approve", "")),
        Ok(UiSubmission::Button(_))
    ));
    let plan = UiPlan::new(&ui, |_| UiSupport::TextFallback).unwrap();
    assert!(plan.check(UiPolicy::RequireNative).is_err());
    assert!(plan.check(UiPolicy::RequireInteractive).is_err());
    plan.check(UiPolicy::TextOnly).unwrap();
    plan.check(UiPolicy::BestEffort).unwrap();
    let mut forged = ui;
    forged.fallback = "forged".into();
    assert!(forged.validate().is_err());
    for b in [
        UiBlock::List(vec![]),
        UiBlock::Steps(vec![]),
        UiBlock::Progress {
            label: "x".into(),
            percent: 101,
        },
        UiBlock::Metric(UiField {
            label: "".into(),
            value: "1".into(),
        }),
    ] {
        assert!(Ui::new(vec![b]).is_err())
    }
}
#[test]
fn selection_mapping_is_checked_against_the_snapshot() {
    let select = |multiple| UiBlock::Select {
        id: "target".into(),
        label: "Target".into(),
        multiple,
        options: vec![
            Button::new("dev", "Development"),
            Button::new("prod", "Production"),
        ],
    };
    assert!(Ui::new(vec![select(false), select(true)]).is_err());
    let ui = Ui::new(vec![select(false)]).unwrap();
    for e in [
        event(Provider::Whatsapp, "dev", "Development"),
        event(Provider::Discord, "target", r#"["dev"]"#),
        event(Provider::Slack, "target", "dev"),
    ] {
        assert!(
            matches!(ui.submission(&e),Ok(UiSubmission::Choice{id,values}) if id=="target"&&values==["dev"])
        );
    }
    assert!(
        ui.submission(&event(Provider::Slack, "other", "dev"))
            .is_err()
    );
    let multi = Ui::new(vec![select(true)]).unwrap();
    for s in ["bad", "[]", r#"["dev","dev"]"#, r#"["other"]"#] {
        assert!(
            multi
                .submission(&event(Provider::Web, "target", s))
                .is_err()
        )
    }
    assert!(
        multi
            .submission(&event(Provider::Web, "target", r#"["dev","prod"]"#))
            .is_ok()
    );
}
#[test]
fn forms_validate_every_field() {
    let inputs = [
        ("name", InputKind::Text),
        ("count", InputKind::Number),
        ("date", InputKind::Date),
        ("time", InputKind::Time),
        ("agree", InputKind::Checkbox),
    ]
    .into_iter()
    .map(|(k, kind)| UiInput {
        id: k.into(),
        label: k.into(),
        kind,
        required: true,
    })
    .collect();
    let ui = Ui::new(vec![UiBlock::Form {
        id: "save".into(),
        submit: "Save".into(),
        inputs,
    }])
    .unwrap();
    let valid =
        json!({"name":"test","count":"5","date":"2024-02-29","time":"23:59","agree":"true"});
    let submit =
        |data: serde_json::Value| ui.submission(&event(Provider::Web, "save", &data.to_string()));
    assert!(matches!(
        submit(valid.clone()),
        Ok(UiSubmission::Form { .. })
    ));
    for (k, v) in [
        ("unknown", "x"),
        ("name", " "),
        ("count", "NaN"),
        ("time", "24:00"),
        ("date", "2023-02-29"),
        ("date", "bad"),
        ("agree", "false"),
    ] {
        let mut data = valid.clone();
        data[k] = json!(v);
        assert!(submit(data).is_err())
    }
    assert!(
        Ui::new(vec![UiBlock::Form {
            id: "bad".into(),
            submit: "Bad".into(),
            inputs: vec![]
        }])
        .is_err()
    );
}

#[test]
fn schema_limits_controls_by_destination() {
    for provider in [
        Provider::Slack,
        Provider::Teams,
        Provider::Github,
        Provider::Discord,
        Provider::Whatsapp,
        Provider::Web,
    ] {
        let schema = UiDocument::schema_for(provider);
        let variants = schema["$defs"]["UiBlock"]["oneOf"].as_array().unwrap();
        let has = |name: &str| variants.iter().any(|v| v["required"][0] == name);
        assert_eq!(
            has("form"),
            matches!(provider, Provider::Teams | Provider::Web)
        );
        assert_eq!(has("select"), provider != Provider::Github);
        if provider == Provider::Whatsapp {
            let choice = variants
                .iter()
                .find(|v| v["required"][0] == "select")
                .unwrap();
            assert_eq!(
                choice["properties"]["select"]["properties"]["multiple"]["const"],
                false
            );
        }
    }
}

#[test]
fn chart_and_decision_have_a_text_equivalent() {
    let ui = Ui::builder()
        .bar_chart(
            "Tests",
            [UiPoint {
                label: "Unit".into(),
                value: u32::MAX,
            }],
        )
        .details("Notes", "Passed")
        .approval("Ship?", "yes", "no")
        .build()
        .unwrap();
    assert!(ui.fallback.contains("▰▰▰▰▰▰▰▰▰▰▰▰ 4294967295"));
    assert!(ui.fallback.contains("**Notes**\n\nPassed"));
    assert!(ui.interactive());
    assert!(Ui::builder().bar_chart("Empty", []).build().is_err());
    assert!(Ui::builder().details("", "Missing").build().is_err());
}
