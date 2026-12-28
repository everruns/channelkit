use channelkit::*;
use serde_json::json;

#[test]
fn generated_chart_preserves_data_and_updates_atomically() {
    let input = json!({"version":"1","blocks":[{"id":"latency","block":{"chart":{
    "type":"line","title":"Latency","labels":["Mon","Tue","Wed"],
    "series":[{"name":"P50","values":[1,3,5]},{"name":"P95","values":[6,4,8]}],
    "format":{"type":"unit","unit":"ms"},"threshold":7
    }}}]});
    let mut doc = UiDocument::parse(&input.to_string()).unwrap();
    let ui = doc.render().unwrap();
    assert!(ui.fallback.contains("P50 ▁▅█"));
    assert!(ui.fallback.contains("Threshold: 7 ms"));
    let UiBlock::Chart(chart) = &ui.blocks[0] else {
        panic!()
    };
    assert!(
        chart
            .markdown_table()
            .unwrap()
            .contains("| Tue | 3 ms | 4 ms |")
    );
    assert!(
        UiDocument::schema_for(Provider::Web)["$defs"]["Chart"]["properties"]["series"]["maxItems"]
            == 6
    );
    let updated = Chart::new(ChartKind::Gauge, "CPU", ["Used"]).series("Load", [75]);
    assert!(doc.update_chart(0, "missing", updated.clone()).is_err());
    assert!(
        doc.update_chart(0, "latency", updated.clone().threshold(100.))
            .is_err()
    );
    assert_eq!(doc.revision, 0);
    assert!(
        doc.update_chart(0, "latency", updated.clone())
            .unwrap()
            .fallback
            .contains("75%")
    );
    assert!(doc.update_chart(0, "latency", updated).is_err());
    let mut unsafe_input = input;
    unsafe_input["blocks"][0]["block"]["chart"]["url"] = json!("https://example.org");
    assert!(UiDocument::parse(&unsafe_input.to_string()).is_err());
}

#[test]
fn builders_formats_and_fallback() {
    let ui = Ui::builder()
        .line_chart("Trend", ["A", "B"], [5, 5])
        .donut_chart("Share", [("A", 1), ("B", 2)])
        .build()
        .unwrap();
    assert!(ui.fallback.contains("▄▄"));
    assert!(ui.fallback.contains("B: 2"));
    let sales = Chart::new(ChartKind::Bar, "Revenue", ["A|B"])
        .series("Net", [-2.5])
        .format(ChartFormat::Currency {
            currency: "USD".into(),
        });
    assert!(sales.markdown_table().unwrap().contains(r"A\|B | USD -2.5"));
    assert!(sales.summary().unwrap().contains("USD -2.5"));
    let percent = Chart::new(ChartKind::Area, "Activity", ["A", "B"])
        .series("Active", [2, 5])
        .format(ChartFormat::Percent);
    assert!(percent.summary().unwrap().contains("5%"));
}
#[test]
fn bounds_and_invalid_combinations_are_rejected() {
    let pair = |kind| Chart::new(kind, "Q", ["x", "y"]);
    let line = pair(ChartKind::Line).series("A", [0, 1]);
    let bad = [
        pair(ChartKind::Line),
        pair(ChartKind::Bar).series("S", [1]),
        pair(ChartKind::Area).series("S", [1., f64::NAN]),
        pair(ChartKind::Line).series("S", [f64::INFINITY, 0.]),
        line.clone().series("A", [1, 2]),
        line.clone().threshold(f64::NAN),
        line.clone().format(ChartFormat::Currency {
            currency: "bad".into(),
        }),
        line.format(ChartFormat::Unit { unit: "".into() }),
        Chart::new(ChartKind::Line, "Q", ["A"]).series("A", [1]),
        Chart::new(ChartKind::Bar, "Q", ["A", "A"]).series("A", [1, 2]),
        Chart::new(ChartKind::Bar, "Q", (0..65).map(|i| i.to_string())).series("A", [1; 65]),
        pair(ChartKind::Donut).series("A", [-1, 3]),
        pair(ChartKind::Donut).series("A", [0, 0]),
        pair(ChartKind::Sparkline)
            .series("A", [1, 2])
            .series("B", [2, 3]),
        Chart::new(ChartKind::Gauge, "Q", ["A"]).series("A", [101]),
    ];
    for chart in bad {
        assert!(chart.validate().is_err());
        assert!(Ui::builder().chart(chart).build().is_err());
    }
}
