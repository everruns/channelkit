#![doc=include_str!("../docs/charts.md")]
use channelkit::{Chart, ChartKind, Error, Result};
use resvg::{tiny_skia, usvg};
use std::fmt::Write;

mod delivery;
mod portable;
pub use delivery::*;
pub use portable::svg_spec;

/// Host-selected colors. RGB bytes prevent style or markup injection.
#[derive(Clone, Copy)]
pub struct Theme {
    pub background: [u8; 3],
    pub foreground: [u8; 3],
    pub grid: [u8; 3],
    pub palette: [[u8; 3]; 8],
}
impl Theme {
    pub const LIGHT: Self = Self {
        background: [255, 255, 255],
        foreground: [25, 39, 63],
        grid: [220, 227, 237],
        palette: [
            [25, 103, 210],
            [0, 139, 116],
            [199, 82, 17],
            [136, 74, 191],
            [190, 52, 96],
            [24, 133, 164],
            [165, 121, 14],
            [90, 104, 127],
        ],
    };
    pub const DARK: Self = Self {
        background: [18, 30, 50],
        foreground: [232, 239, 249],
        grid: [53, 69, 91],
        palette: [
            [121, 174, 255],
            [67, 218, 187],
            [255, 156, 91],
            [193, 152, 255],
            [250, 125, 158],
            [76, 202, 235],
            [245, 201, 95],
            [168, 185, 206],
        ],
    };
}

fn color([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
fn text(out: &mut String, x: f64, y: f64, size: u32, anchor: &str, label: &str) {
    write!(
        out,
        r#"<text x="{x}" y="{y}" font-size="{size}" text-anchor="{anchor}">{}</text>"#,
        escape(label)
    )
    .unwrap();
}
fn tick(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if !(0.01..100000.).contains(&v.abs()) {
        format!("{v:.2e}")
    } else {
        format!("{v:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

/// Render a validated chart in a fixed 960 × 540 view box. All text is escaped.
pub fn svg(chart: &Chart, theme: Theme) -> Result<String> {
    let summary = chart.summary()?;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 960 540" role="img" font-family="sans-serif" fill="{}"><title>{}</title><desc>{}</desc><rect width="960" height="540" fill="{}"/>"#,
        color(theme.foreground),
        escape(&chart.title),
        escape(&summary),
        color(theme.background)
    );
    text(&mut out, 40., 54., 28, "start", &short(&chart.title, 48));
    match chart.kind {
        ChartKind::Donut | ChartKind::Gauge => radial(&mut out, chart, theme),
        _ => cartesian(&mut out, chart, theme),
    }
    out.push_str("</svg>");
    Ok(out)
}

fn radial(out: &mut String, c: &Chart, t: Theme) {
    let gauge = c.kind == ChartKind::Gauge;
    let values = &c.series[0].values;
    let sum = values.iter().sum::<f64>();
    let total = if gauge { 100. } else { sum };
    let circumference = std::f64::consts::TAU * 144.;
    let cx = if gauge { 480. } else { 260. };
    write!(
        out,
        r#"<circle cx="{cx}" cy="290" r="144" fill="none" stroke="{}" stroke-width="54"/>"#,
        color(t.grid)
    )
    .unwrap();
    let mut offset = 0.;
    for (i, v) in values.iter().enumerate() {
        let length = v / total * circumference;
        let ink = color(t.palette[i]);
        if length > 0. {
            write!(out,r#"<circle cx="{cx}" cy="290" r="144" fill="none" stroke="{ink}" stroke-width="54" transform="rotate(-90 {cx} 290)" stroke-dasharray="{length} {circumference}" stroke-dashoffset="-{offset}"/>"#).unwrap();
        }
        offset += length;
        if !gauge {
            let y = 290. + (i as f64 - (values.len() - 1) as f64 / 2.) * 46.;
            write!(out, r#"<circle cx="495" cy="{y}" r="7" fill="{ink}"/>"#).unwrap();
            text(out, 515., y + 6., 18, "start", &short(&c.labels[i], 18));
            text(
                out,
                915.,
                y + 6.,
                18,
                "end",
                &short(&c.display_value(*v), 16),
            );
        }
    }
    text(
        out,
        cx,
        293.,
        27,
        "middle",
        &short(&c.display_value(sum), 12),
    );
    text(
        out,
        cx,
        325.,
        16,
        "middle",
        &short(
            if gauge {
                &c.labels[0]
            } else {
                &c.series[0].name
            },
            18,
        ),
    );
}

fn cartesian(out: &mut String, c: &Chart, t: Theme) {
    let n = c.labels.len();
    let count = c.series.len();
    let stacked = c.kind == ChartKind::StackedBar;
    let bars = stacked || c.kind == ChartKind::Bar;
    let spark = c.kind == ChartKind::Sparkline;
    let (mut low, mut high) = (0_f64, 0_f64);
    for i in 0..n {
        let (mut neg, mut pos) = (0., 0.);
        for series in &c.series {
            let v = series.values[i];
            if stacked {
                if v < 0. { neg += v } else { pos += v }
            } else {
                neg = f64::min(neg, v);
                pos = f64::max(pos, v)
            }
        }
        low = low.min(neg);
        high = high.max(pos);
    }
    if let Some(v) = c.threshold {
        low = low.min(v);
        high = high.max(v)
    }
    if low == high {
        high = low + 1.
    }
    let y = |v: f64| 448. - (v - low) / (high - low) * 286.;
    let step = 800. / if bars { n as f64 } else { (n - 1) as f64 };
    let x = |i: usize| 110. + step * (i as f64 + if bars { 0.5 } else { 0. });
    let grid = color(t.grid);
    if !spark {
        for i in 0..=4 {
            let v = low + (high - low) * i as f64 / 4.;
            let row = y(v);
            write!(out, r#"<path d="M110 {row}h800" stroke="{grid}"/>"#).unwrap();
            text(out, 96., row + 5., 15, "end", &tick(v));
        }
    }
    let stride = (n - 1).div_ceil(6);
    for i in 0..n {
        if i == n - 1 || i == 0 || (!spark && i % stride == 0 && n - 1 - i >= stride) {
            text(out, x(i), 482., 15, "middle", &short(&c.labels[i], 10));
        }
    }
    let mut positive = vec![0.; n];
    let mut negative = vec![0.; n];
    for (j, s) in c.series.iter().enumerate() {
        let ink = color(t.palette[j]);
        let left = 40. + (j % 3) as f64 * 300.;
        let top = 93. + (j / 3) as f64 * 30.;
        write!(
            out,
            r#"<circle cx="{left}" cy="{top}" r="6" fill="{ink}"/>"#
        )
        .unwrap();
        text(
            out,
            left + 15.,
            top + 5.,
            16,
            "start",
            &short(
                &format!(
                    "{} · {}",
                    short(&s.name, 14),
                    c.display_value(s.values[n - 1])
                ),
                28,
            ),
        );
        if bars {
            let width = step * 0.76 / if stacked { 1. } else { count as f64 };
            for (i, &value) in s.values.iter().enumerate() {
                let baseline = if value < 0. {
                    &mut negative[i]
                } else {
                    &mut positive[i]
                };
                let start = if stacked { *baseline } else { 0. };
                *baseline += value;
                let left = x(i) - step * 0.38 + if stacked { 0. } else { j as f64 * width };
                let top = y(start + value).min(y(start));
                let height = (y(start + value) - y(start)).abs();
                write!(
                    out,
                    r#"<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="{ink}"/>"#
                )
                .unwrap();
            }
        } else {
            let mut path = String::new();
            for (i, v) in s.values.iter().enumerate() {
                write!(path, "{}{} {}", if i == 0 { "M" } else { "L" }, x(i), y(*v)).unwrap();
            }
            if c.kind == ChartKind::Area {
                write!(
                    out,
                    r#"<path d="{path}L910 {0}L110 {0}Z" fill="{ink}" fill-opacity=".16"/>"#,
                    y(0.)
                )
                .unwrap();
            }
            write!(out,r#"<path d="{path}" fill="none" stroke="{ink}" stroke-linejoin="round" stroke-width="4"/>"#).unwrap();
        }
    }
    if let Some(v) = c.threshold {
        write!(
            out,
            r#"<path d="M110 {}h800" stroke="{}" stroke-width="2" stroke-dasharray="7 5"/>"#,
            y(v),
            color(t.foreground)
        )
        .unwrap();
        text(
            out,
            110.,
            520.,
            16,
            "start",
            &format!("Threshold: {}", c.display_value(v)),
        );
    }
}

/// Reuse a font database for a batch. Only generated SVG is accepted by the rasterizer.
pub struct Renderer {
    options: usvg::Options<'static>,
}
impl Renderer {
    /// Discover installed fonts once. Supply trusted font bytes instead in minimal containers.
    pub fn system() -> Result<Self> {
        let mut options = usvg::Options::default();
        options.fontdb_mut().load_system_fonts();
        Self::with_fonts(options)
    }
    pub fn with_font(bytes: Vec<u8>) -> Result<Self> {
        let mut options = usvg::Options::default();
        options.fontdb_mut().load_font_data(bytes);
        Self::with_fonts(options)
    }
    fn with_fonts(mut options: usvg::Options<'static>) -> Result<Self> {
        let db = options.fontdb_mut();
        let family = db
            .faces()
            .filter_map(|f| f.families.first())
            .map(|f| f.0.clone())
            .min_by_key(|name| {
                ["DejaVu Sans", "Arial", "Liberation Sans", "Noto Sans"]
                    .iter()
                    .position(|n| n == name)
                    .unwrap_or(4)
            })
            .ok_or(Error::Unsupported("no chart font"))?;
        db.set_sans_serif_family(family.clone());
        options.font_family = family;
        Ok(Self { options })
    }
    /// PNG bytes at 960×540 or 1920×1080. No network, disk output or implicit upload.
    pub fn png(&self, c: &Chart, theme: Theme, scale: u8) -> Result<Vec<u8>> {
        self.raster(svg(c, theme)?, scale)
    }
    /// Render a validated ChartSpec. Fails on invalid data, scale or raster allocation.
    pub fn png_spec(&self, c: &channelkit::ChartSpec, theme: Theme, scale: u8) -> Result<Vec<u8>> {
        self.raster(svg_spec(c, theme)?, scale)
    }
    fn raster(&self, xml: String, scale: u8) -> Result<Vec<u8>> {
        if !matches!(scale, 1 | 2) {
            return Err(Error::InvalidInput("chart scale"));
        }
        let tree = usvg::Tree::from_str(&xml, &self.options)
            .map_err(|_| Error::InvalidInput("chart SVG"))?;
        let size = u32::from(scale);
        let mut pixmap = tiny_skia::Pixmap::new(960 * size, 540 * size)
            .ok_or(Error::Capacity("chart raster"))?;
        let factor = f32::from(scale);
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(factor, factor),
            &mut pixmap.as_mut(),
        );
        pixmap
            .encode_png()
            .map_err(|_| Error::Capacity("chart PNG"))
    }
}
