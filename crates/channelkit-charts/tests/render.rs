use channelkit::*;
use channelkit_charts::*;
use resvg::tiny_skia::Pixmap;

fn fixture() -> UiDocument {
    UiDocument::parse(include_str!("../../channelkit-web/examples/charts.json")).unwrap()
}
#[test]
fn all_gallery_charts_produce_visible_pixels_and_accessible_svg() {
    let renderer = Renderer::system().unwrap();
    let doc = fixture();
    assert_eq!(doc.blocks.len(), 10);
    for node in doc.blocks {
        if matches!(node.block, UiBlock::Plot(_)) {
            continue;
        }
        let UiBlock::Chart(chart) = node.block else {
            panic!()
        };
        let xml = svg(&chart, Theme::LIGHT).unwrap();
        assert!(xml.contains("<desc>") && xml.contains(&chart.title) && !xml.contains("NaN"));
        let png = renderer.png(&chart, Theme::DARK, 1).unwrap();
        let image = Pixmap::decode_png(&png).unwrap();
        assert_eq!((image.width(), image.height()), (960, 540));
        assert!(image.pixels().iter().filter(|p| p.red() > 60).count() > 1200);
    }
}
#[test]
fn escaped_content_bounds_and_signed_stacks() {
    let chart = Chart::new(ChartKind::StackedBar, "<script> & demo", ["A", "B", "C"])
        .series("Long series label & name", [-3, 0, 400000])
        .series("second", [-5, 2, 3]);
    let xml = svg(&chart, Theme::LIGHT).unwrap();
    assert!(!xml.contains("<script>"));
    assert!(xml.contains("&lt;script&gt; &amp;"));
    let renderer = Renderer::system().unwrap();
    assert!(Renderer::with_font(vec![1, 2, 3]).is_err());
    assert!(renderer.png(&chart, Theme::LIGHT, 3).is_err());
    let zero = Chart::new(ChartKind::Bar, "Count", ["A"]).series("Count", [0]);
    let image = Pixmap::decode_png(&renderer.png(&zero, Theme::LIGHT, 2).unwrap()).unwrap();
    assert_eq!((image.width(), image.height()), (1920, 1080));
    assert!(svg(&Chart::new(ChartKind::Line, "Empty", ["X"]), Theme::DARK).is_err());
}
#[test]
fn delivery_is_explicit_and_does_no_io() {
    let renderer = Renderer::system().unwrap();
    let chart = Chart::new(ChartKind::Line, "Latency <b>", ["A", "B"])
        .series("Series", [1, 2])
        .threshold(3.);
    let prepare = |provider, url| renderer.prepare(provider, &chart, Theme::LIGHT, url);
    let url = Some("https://example.org/plot(a).png?x=1&y=2");
    for p in [Provider::Slack, Provider::Teams, Provider::Discord] {
        let Delivery::Message(Content::Ui(ui)) = prepare(p, url).unwrap() else {
            panic!()
        };
        assert!(matches!(&ui.blocks[0],UiBlock::Image{url,..} if url.contains("%28a%29")));
    }
    for p in [Provider::Slack, Provider::Whatsapp] {
        assert!(
            matches!(prepare(p,None).unwrap(),Delivery::Upload{png,..} if png.starts_with(b"\x89PNG"))
        );
    }
    for p in [Provider::Github, Provider::Linear] {
        assert!(
            matches!(prepare(p,url).unwrap(),Delivery::Message(Content::Markdown(text)) if text.contains("| A | 1 |"))
        );
    }
    assert!(matches!(
        prepare(Provider::Web, None).unwrap(),
        Delivery::Message(Content::Ui(_))
    ));
    assert!(
        matches!(prepare(Provider::X,url).unwrap(),Delivery::Message(Content::Text(text)) if text.contains("https://"))
    );
    assert!(matches!(
        prepare(Provider::Teams, None).unwrap(),
        Delivery::Message(Content::Text(_))
    ));
    let Delivery::Email { html, text } = prepare(Provider::Agentmail, url).unwrap() else {
        panic!()
    };
    assert!(
        html.contains("<table>")
            && html.contains("&lt;b&gt;")
            && html.contains("&amp;y=2")
            && text.contains("Threshold: 3")
    );
    for bad in ["http://example.org", "https://user@example.org", "invalid"] {
        assert!(prepare(Provider::Teams, Some(bad)).is_err())
    }
}

#[test]
fn shared_examples_render_in_both_formats() {
    let renderer = Renderer::system().unwrap();
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../channelkit/src/chart_cases.json")).unwrap();
    for case in cases["valid"].as_array().unwrap() {
        let mut spec = ChartSpec::parse(&case.to_string()).unwrap();
        spec.title = "<script> &".into();
        let xml = svg_spec(&spec, Theme::LIGHT).unwrap();
        assert!(
            xml.contains("&lt;script&gt; &amp;")
                && !xml.contains("<script>")
                && !xml.contains("NaN")
        );
        let png = renderer.png_spec(&spec, Theme::DARK, 1).unwrap();
        let image = Pixmap::decode_png(&png).unwrap();
        assert!(image.pixels().iter().filter(|p| p.red() > 60).count() > 1000);
        spec.series.clear();
        assert!(svg_spec(&spec, Theme::LIGHT).is_err());
    }
}
