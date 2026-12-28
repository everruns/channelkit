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

#[test]
fn shared_tuika_cases_and_ui_schema() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../src/chart_cases.json")).unwrap();
    assert!(ChartSpec::schema()["properties"]["x"].is_object());
    assert!(UiDocument::schema()["$defs"]["ChartSpec"].is_object());
    for case in cases["valid"].as_array().unwrap() {
        let spec = ChartSpec::parse(&case.to_string()).unwrap();
        let doc = json!({"version":"1","blocks":[{"id":"sample","block":{"plot":case}}]});
        let ui = UiDocument::parse(&doc.to_string())
            .unwrap()
            .render()
            .unwrap();
        assert_eq!(ui, Ui::builder().plot(spec.clone()).build().unwrap());
        assert_eq!(
            ChartSpec::parse(&serde_json::to_string(&spec).unwrap()).unwrap(),
            spec
        );
        let plan = spec.geometry().unwrap();
        match spec.title.as_str() {
            "Mix" => assert_eq!(plan.ranges[1], [[75., 100.], [0., 0.]]),
            "Net" => assert_eq!(plan.ranges[1], [[3., 2.], [1., -1.]]),
            "Latency" => {
                assert_eq!(plan.domain, [0., 100.]);
                assert!(ui.fallback.contains("5…30ms") && ui.fallback.contains("Deploy (X) 1"));
            }
            _ => {}
        }
    }
    for case in cases["invalid"].as_array().unwrap() {
        assert!(ChartSpec::parse(&case.to_string()).is_err(), "{case}");
        let doc = json!({"version":"1","blocks":[{"id":"sample","block":{"plot":case}}]});
        assert!(UiDocument::parse(&doc.to_string()).is_err());
    }
}

#[test]
fn classic_conversion_and_portable_limits() {
    for node in UiDocument::parse(include_str!("../../channelkit-web/examples/charts.json"))
        .unwrap()
        .blocks
    {
        if let UiBlock::Chart(chart) = node.block {
            ChartSpec::try_from(&chart).unwrap().validate().unwrap();
        }
    }
    let diverging = Chart::new(ChartKind::StackedBar, "T", ["a"])
        .series("A", [3])
        .series("B", [-2]);
    assert!(ChartSpec::try_from(&diverging).is_err());
    let base = Chart::new(ChartKind::Line, "T", ["a", "b"])
        .series("A", [2, 3])
        .threshold(4.);
    let mut spec = ChartSpec::try_from(&base).unwrap();
    spec.references = vec![spec.references[0].clone(); 5];
    assert!(spec.validate().is_err());
    spec.references.clear();
    spec.series[0].values[0] = f64::NAN;
    assert!(spec.geometry().is_err());
    assert!(Ui::builder().plot(spec).build().is_err());
    let too_many =
        Chart::new(ChartKind::Bar, "T", (0..65).map(|n| n.to_string())).series("A", [0.; 65]);
    assert!(ChartSpec::try_from(&too_many).is_err());
}
