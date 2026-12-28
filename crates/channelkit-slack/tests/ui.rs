use channelkit::{
    Align, Content, ConversationKey, Error, MessageRef, Provider, Ui, UiBlock, UiButton, UiColumn,
    UiField, UiTable,
};
use channelkit_slack::{Slack, SlackPostOptions, ui_payloads};
use channelkit_test_support::Server;
use serde_json::{Value, json};

fn slack(origin: &str) -> Slack {
    Slack::new("install", "T1", "synthetic-token", "synthetic-secret")
        .unwrap()
        .api_origin(origin)
        .unwrap()
}
fn target() -> ConversationKey {
    ConversationKey::new(Provider::Slack, "install", "C1", Some("1".into())).unwrap()
}
fn button(id: &str, label: &str) -> UiButton {
    UiButton {
        id: id.into(),
        label: label.into(),
        value: Some(format!("{id}-value")),
        url: None,
        primary: false,
        confirm: None,
    }
}
fn report() -> Ui {
    Ui::new(vec![
        UiBlock::Heading("🟡 Daily report · Sat, Nov 28".into()),
        UiBlock::Context("<@U1> 2 items need you".into()),
        UiBlock::Fields(vec![
            UiField {
                label: "Shipped".into(),
                value: "2".into(),
            },
            UiField {
                label: "Cost".into(),
                value: "about $0.35".into(),
            },
        ]),
        UiBlock::Divider,
        UiBlock::Table(UiTable {
            columns: vec![
                UiColumn {
                    title: "Pull request".into(),
                    align: Align::Left,
                },
                UiColumn {
                    title: "Cost".into(),
                    align: Align::Right,
                },
            ],
            rows: vec![
                vec![
                    "[tuika#197](https://github.com/everruns/tuika/pull/197)".into(),
                    "$0.08".into(),
                ],
                vec!["**bold** `code`".into()],
            ],
        }),
        UiBlock::Text("**1 · everruns#5702** needs workflow pins".into()),
        UiBlock::Actions(vec![
            UiButton {
                primary: true,
                confirm: Some("Merge everruns#5702 as is".into()),
                ..button("ui:1", "Merge as is")
            },
            UiButton {
                url: Some("https://github.com/everruns/everruns/pull/5702".into()),
                value: None,
                ..button("ui:2", "Open PR")
            },
        ]),
        UiBlock::Image {
            url: "https://example.com/chart.png".into(),
            alt: "chart".into(),
        },
    ])
    .unwrap()
}

#[test]
fn report_renders_as_native_blocks() {
    let payloads = ui_payloads(&report()).unwrap();
    assert_eq!(payloads.len(), 1);
    let blocks = payloads[0]["blocks"].as_array().unwrap();
    let kinds = blocks
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            "header", "context", "section", "divider", "table", "markdown", "actions", "image"
        ]
    );
    // User references survive so the host mention still notifies.
    assert_eq!(blocks[1]["elements"][0]["text"], "<@U1> 2 items need you");
    assert_eq!(blocks[2]["fields"][1]["text"], "*Cost*\nabout $0.35");
    let table = &blocks[4];
    assert_eq!(table["column_settings"][1]["align"], "right");
    assert_eq!(table["rows"].as_array().unwrap().len(), 3);
    assert_eq!(
        table["rows"][1][0]["elements"][0]["elements"][0],
        json!({"type":"link","url":"https://github.com/everruns/tuika/pull/197","text":"tuika#197"})
    );
    assert_eq!(
        table["rows"][1][1],
        json!({"type":"raw_text","text":"$0.08"})
    );
    // A short row is padded, never shifted.
    assert_eq!(table["rows"][2][1], json!({"type":"raw_text","text":" "}));
    assert_eq!(
        table["rows"][2][0]["elements"][0]["elements"][2]["style"],
        json!({"bold":false,"code":true})
    );
    let merge = &blocks[6]["elements"][0];
    assert_eq!(merge["style"], "primary");
    assert_eq!(merge["value"], "ui:1-value");
    assert_eq!(
        merge["confirm"]["text"]["text"],
        "Merge everruns#5702 as is"
    );
    assert_eq!(
        blocks[6]["elements"][1]["url"],
        "https://github.com/everruns/everruns/pull/5702"
    );
    assert!(
        payloads[0]["text"]
            .as_str()
            .unwrap()
            .starts_with("**🟡 Daily report")
    );
}

#[test]
fn oversized_blocks_fall_back_to_markdown_before_any_write() {
    let long_heading = Ui::new(vec![UiBlock::Heading("h".repeat(151))]).unwrap();
    let payloads = ui_payloads(&long_heading).unwrap();
    assert_eq!(payloads[0]["blocks"][0]["type"], "markdown");

    let rows = (0..100).map(|i| vec![i.to_string()]).collect();
    let big_table = Ui::new(vec![UiBlock::Table(UiTable {
        columns: vec![UiColumn {
            title: "n".into(),
            align: Align::Left,
        }],
        rows,
    })])
    .unwrap();
    assert_eq!(
        ui_payloads(&big_table).unwrap()[0]["blocks"][0]["type"],
        "markdown"
    );

    let many = Ui::new((0..51).map(|_| UiBlock::Divider).collect()).unwrap();
    assert_eq!(
        ui_payloads(&many).unwrap()[0]["blocks"][0]["type"],
        "markdown"
    );

    let long_label = Ui::new(vec![UiBlock::Actions(vec![button("a", &"l".repeat(76))])]).unwrap();
    assert_eq!(
        ui_payloads(&long_label).unwrap()[0]["blocks"][0]["type"],
        "markdown"
    );
}

#[test]
fn a_second_table_is_drawn_as_markdown() {
    let table = || {
        UiBlock::Table(UiTable {
            columns: vec![UiColumn {
                title: "a".into(),
                align: Align::Center,
            }],
            rows: vec![vec!["1".into()]],
        })
    };
    let payloads = ui_payloads(&Ui::new(vec![table(), table()]).unwrap()).unwrap();
    assert_eq!(payloads[0]["blocks"][0]["type"], "table");
    assert_eq!(payloads[0]["blocks"][1]["type"], "markdown");
    assert_eq!(payloads[0]["blocks"][1]["text"], "| a |\n| :---: |\n| 1 |");
}

#[tokio::test]
async fn invalid_blocks_permits_exactly_one_markdown_send() {
    let server = Server::start(vec![
        (200, json!({"ok":false,"error":"invalid_blocks"})),
        (200, json!({"ok":true,"ts":"2"})),
    ])
    .await;
    let receipt = slack(&server.origin)
        .post_with_options(
            &target(),
            Content::Ui(report()),
            &SlackPostOptions::default(),
        )
        .await
        .unwrap();
    assert_eq!(receipt.messages[0].id, "2");
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let second: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(second["blocks"][0]["type"], "markdown");
    assert!(
        second["blocks"][0]["text"]
            .as_str()
            .unwrap()
            .contains("| Pull request | Cost |")
    );
    assert_eq!(second["thread_ts"], "1");
}

#[tokio::test]
async fn other_refusals_are_not_retried() {
    let server = Server::start(vec![(200, json!({"ok":false,"error":"channel_not_found"}))]).await;
    let result = slack(&server.origin)
        .post_ui(&target(), &report(), &SlackPostOptions::default(), None)
        .await;
    assert!(matches!(result, Err(Error::Rejected { code }) if code == "channel_not_found"));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn edits_require_one_message() {
    let server = Server::start(vec![(200, json!({"ok":true}))]).await;
    let slack = slack(&server.origin);
    let reference = MessageRef {
        conversation: target(),
        id: "2".into(),
    };
    channelkit::Adapter::edit(&slack, &reference, Content::Ui(report()))
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&server.requests.lock().unwrap()[0].body).unwrap();
    assert_eq!(payload["blocks"][0]["type"], "header");
}

#[tokio::test]
async fn settle_actions_keeps_blocks_and_replaces_buttons() {
    let server = Server::start(vec![
        (
            200,
            json!({"ok":true,"messages":[{"ts":"2","text":"report","blocks":[
                {"type":"header","text":{"type":"plain_text","text":"Daily"}},
                {"type":"actions","elements":[]}
            ]}]}),
        ),
        (200, json!({"ok":true})),
    ])
    .await;
    let slack = slack(&server.origin);
    let reference = MessageRef {
        conversation: target(),
        id: "2".into(),
    };
    slack
        .settle_actions(&reference, "<@U1> chose *Merge as is*")
        .await
        .unwrap();
    assert!(matches!(
        slack.settle_actions(&reference, " ").await,
        Err(Error::InvalidInput(_))
    ));
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].path.contains("conversations.replies"));
    let update: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(update["text"], "report");
    assert_eq!(update["blocks"][0]["type"], "header");
    assert_eq!(update["blocks"][1]["type"], "context");
    assert_eq!(update["blocks"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn settle_actions_refuses_a_message_it_cannot_read_back() {
    let server = Server::start(vec![(200, json!({"ok":true,"messages":[]}))]).await;
    let top_level = ConversationKey::new(Provider::Slack, "install", "C1", None).unwrap();
    let result = slack(&server.origin)
        .settle_actions(
            &MessageRef {
                conversation: top_level,
                id: "2".into(),
            },
            "done",
        )
        .await;
    assert!(matches!(result, Err(Error::InvalidResponse)));
    assert!(
        server.requests.lock().unwrap()[0]
            .path
            .contains("conversations.history")
    );
}

#[tokio::test]
async fn strict_interactions_never_retry_as_markdown() {
    use channelkit::{Adapter, Button, UiPolicy};
    let server = Server::start(vec![(200, json!({"ok":false,"error":"invalid_blocks"}))]).await;
    let adapter = slack(&server.origin);
    let ui = Ui::new(vec![UiBlock::Select {
        id: "pick".into(),
        label: "Choose".into(),
        multiple: true,
        options: vec![Button::new("one", "One")],
    }])
    .unwrap();
    assert_eq!(
        ui_payloads(&ui).unwrap()[0]["blocks"][0]["elements"][0]["type"],
        "multi_static_select"
    );
    assert!(matches!(
        adapter
            .post_ui_with_policy(&target(), ui, UiPolicy::RequireInteractive)
            .await,
        Err(Error::Rejected { .. })
    ));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}
