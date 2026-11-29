#![cfg(feature = "http")]
use channelkit::{
    Align, Content, Ui, UiBlock, UiButton, UiColumn, UiField, UiTable, http::provider::text,
};

fn button(id: &str) -> UiButton {
    UiButton {
        id: id.into(),
        label: "Go".into(),
        value: None,
        url: None,
        primary: false,
        confirm: None,
    }
}

#[test]
fn fallback_is_markdown_of_every_block() {
    let ui = Ui::new(vec![
        UiBlock::Heading("Report".into()),
        UiBlock::Context("small".into()),
        UiBlock::Fields(vec![UiField {
            label: "Cost".into(),
            value: "$1".into(),
        }]),
        UiBlock::Table(UiTable {
            columns: vec![
                UiColumn {
                    title: "a|b".into(),
                    align: Align::Left,
                },
                UiColumn {
                    title: "n".into(),
                    align: Align::Right,
                },
            ],
            rows: vec![vec!["x\ny".into()]],
        }),
        UiBlock::Divider,
        UiBlock::Image {
            url: "https://example.com/a.png".into(),
            alt: "chart".into(),
        },
        UiBlock::Text("  body  ".into()),
        UiBlock::Actions(vec![
            UiButton {
                url: Some("https://example.com".into()),
                ..button("open")
            },
            button("go"),
        ]),
    ])
    .unwrap();
    assert_eq!(
        ui.fallback,
        "**Report**\n\n_small_\n\n**Cost:** $1\n\n| a\\|b | n |\n| --- | ---: |\n| x y |  |\n\n---\n\n[chart](https://example.com/a.png)\n\nbody\n\n[Go](https://example.com) · **Go**"
    );
    let content = Content::from(ui.clone());
    assert_eq!(content.text(), ui.fallback);
    content.validate().unwrap();
    // Providers without native layout send the fallback.
    assert_eq!(text(content).unwrap(), ui.fallback);
    let json = serde_json::to_value(Content::Ui(ui.clone())).unwrap();
    assert_eq!(
        serde_json::from_value::<Content>(json).unwrap(),
        Content::Ui(ui)
    );
}

#[test]
fn bounds_are_enforced() {
    let bad = [
        vec![],
        vec![UiBlock::Heading(" ".into())],
        vec![UiBlock::Fields(vec![])],
        vec![UiBlock::Fields(
            (0..11)
                .map(|_| UiField {
                    label: "a".into(),
                    value: "b".into(),
                })
                .collect(),
        )],
        vec![UiBlock::Table(UiTable {
            columns: vec![],
            rows: vec![],
        })],
        vec![UiBlock::Table(UiTable {
            columns: vec![UiColumn {
                title: "a".into(),
                align: Align::Center,
            }],
            rows: vec![vec!["1".into(), "2".into()]],
        })],
        vec![UiBlock::Image {
            url: "http://example.com".into(),
            alt: "a".into(),
        }],
        vec![UiBlock::Image {
            url: "https://user@example.com".into(),
            alt: "a".into(),
        }],
        vec![UiBlock::Image {
            url: "https://example.com/a b".into(),
            alt: "a".into(),
        }],
        vec![UiBlock::Actions(vec![])],
        vec![UiBlock::Actions(vec![button("a"), button("a")])],
        vec![UiBlock::Actions(vec![UiButton {
            url: Some("javascript:alert(1)".into()),
            ..button("a")
        }])],
        vec![UiBlock::Actions(vec![UiButton {
            value: Some("v".repeat(2001)),
            ..button("a")
        }])],
        (0..101).map(|_| UiBlock::Divider).collect(),
    ];
    for blocks in bad {
        assert!(Ui::new(blocks).is_err());
    }
    let mut ui = Ui::new(vec![UiBlock::Divider]).unwrap();
    ui.fallback.clear();
    assert!(Content::Ui(ui).validate().is_err());
}
