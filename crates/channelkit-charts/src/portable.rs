use super::{Theme, color, escape, short, svg, text, tick};
use channelkit::{
    Chart, ChartFormat, ChartKind, ChartSpec, Result, SpecAxis, SpecKind, SpecOrientation,
    SpecStack, SpecX,
};
use std::fmt::Write;

/// Render the shared ChartSpec as escaped, self-contained SVG.
/// Reject invalid dimensions and incompatible combinations before layout.
pub fn svg_spec(c: &ChartSpec, t: Theme) -> Result<String> {
    let summary = c.summary()?;
    let first = &c.series[0];
    let labels = c.labels();
    let simple = match first.kind {
        SpecKind::Donut => Some(ChartKind::Donut),
        SpecKind::Gauge => Some(ChartKind::Gauge),
        SpecKind::Sparkline => Some(ChartKind::Sparkline),
        _ => None,
    };
    if let Some(kind) = simple {
        let mut chart =
            Chart::new(kind, &c.title, labels).series(&first.name, first.values.iter().copied());
        if let Some(unit) = &c.y.unit {
            chart = chart.format(ChartFormat::Unit { unit: unit.clone() });
        }
        return svg(&chart, t);
    }
    let fg = color(t.foreground);
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540" viewBox="0 0 960 540" role="img" font-family="sans-serif" fill="{fg}"><title>{}</title><desc>{}</desc><rect width="960" height="540" fill="{}"/>"#,
        escape(&c.title),
        escape(&summary),
        color(t.background)
    );
    text(&mut out, 40., 42., 26, "start", &short(&c.title, 45));
    let unit = if c.stack == SpecStack::Percent {
        "%"
    } else {
        c.y.unit.as_deref().unwrap_or("")
    };
    let axis = format!("{} {unit}", c.y.title.as_deref().unwrap_or(""));
    text(&mut out, 915., 42., 16, "end", &short(&axis, 22));
    let plan = c.geometry()?;
    let [lo, hi] = plan.domain;
    let horizontal = c.orientation == SpecOrientation::Horizontal;
    let bars = c.series.iter().filter(|s| s.kind == SpecKind::Bar).count();
    let n = labels.len();
    let xs: Vec<_> = match &c.x {
        SpecX::Numeric { values } => values.clone(),
        SpecX::Category { .. } => (0..n).map(|i| i as f64).collect(),
    };
    let gap = xs
        .windows(2)
        .map(|w| w[1] - w[0])
        .reduce(f64::min)
        .unwrap_or(1.);
    let pad = if bars > 0 || n == 1 { gap / 2. } else { 0. };
    let span = xs[n - 1] - xs[0] + 2. * pad;
    let pos = |x: f64| (x - xs[0] + pad) / span;
    let val = |v: f64| (v - lo) / (hi - lo);
    let xy = |p: f64, v: f64| {
        if horizontal {
            (120. + 780. * v, 135. + 310. * p)
        } else {
            (120. + 780. * p, 445. - 310. * v)
        }
    };
    let rule = |out: &mut String, a: (f64, f64), b: (f64, f64), ink: &str, dash: &str| {
        write!(
            out,
            r#"<path d="M{} {}L{} {}" stroke="{ink}" stroke-dasharray="{dash}"/>"#,
            a.0, a.1, b.0, b.1
        )
        .unwrap();
    };
    for i in 0..=4 {
        let f = i as f64 / 4.;
        let a = xy(0., f);
        rule(&mut out, a, xy(1., f), &color(t.grid), "none");
        let label = tick(lo + (hi - lo) * f);
        if horizontal {
            text(&mut out, a.0, 472., 15, "middle", &label)
        } else {
            text(&mut out, 105., a.1 + 5., 15, "end", &label)
        }
    }
    let mut previous = -1.;
    for (i, l) in labels.iter().enumerate() {
        let p = pos(xs[i]);
        if p - previous < 0.14 {
            continue;
        }
        previous = p;
        let (x, y) = xy(p, 0.);
        if horizontal {
            text(&mut out, 105., y + 5., 15, "end", &short(l, 10))
        } else {
            text(&mut out, x, 472., 15, "middle", &short(l, 10))
        }
    }
    let mut slot = 0;
    for (j, s) in c.series.iter().enumerate() {
        let ink = color(t.palette[j]);
        let left = 40. + 300. * (j % 3) as f64;
        let top = 76. + 28. * (j / 3) as f64;
        write!(
            out,
            r#"<circle cx="{left}" cy="{top}" r="6" fill="{ink}"/>"#
        )
        .unwrap();
        text(
            &mut out,
            left + 14.,
            top + 5.,
            16,
            "start",
            &short(&s.name, 25),
        );
        let mut path = String::new();
        for (i, &[base, v]) in plan.ranges[j].iter().enumerate() {
            let p = pos(xs[i]);
            if s.kind == SpecKind::Bar {
                let group = 0.76 * gap / span;
                let width = if c.stack == SpecStack::None {
                    group / bars as f64
                } else {
                    group
                };
                let start = p - group / 2. + slot as f64 * width;
                let (x, y) = xy(start, val(base));
                let (a, b) = xy(start + width, val(v));
                write!(
                    out,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{ink}"/>"#,
                    x.min(a),
                    y.min(b),
                    (x - a).abs(),
                    (y - b).abs()
                )
                .unwrap();
                continue;
            }
            let (x, y) = xy(p, val(v));
            if i > 0 && s.kind == SpecKind::Step {
                write!(path, "H{x}V{y}").unwrap()
            } else {
                write!(path, "{}{x} {y}", if i == 0 { "M" } else { "L" }).unwrap()
            }
            if s.markers || s.kind == SpecKind::Scatter {
                write!(out, r#"<circle cx="{x}" cy="{y}" r="4" fill="{ink}"/>"#).unwrap()
            }
        }
        if s.kind == SpecKind::Bar && c.stack == SpecStack::None {
            slot += 1
        }
        if matches!(s.kind, SpecKind::Bar | SpecKind::Scatter) {
            continue;
        }
        if matches!(s.kind, SpecKind::Area | SpecKind::Band) {
            let mut area = path.clone();
            for i in (0..n).rev() {
                let (x, y) = xy(pos(xs[i]), val(plan.ranges[j][i][0]));
                write!(area, "L{x} {y}").unwrap();
            }
            write!(
                out,
                r#"<path d="{area}Z" fill="{ink}" fill-opacity=".32"/>"#
            )
            .unwrap();
        }
        if s.kind != SpecKind::Band {
            let dash = if s.dashed { "7 5" } else { "none" };
            write!(out,r#"<path d="{path}" stroke="{ink}" stroke-width="3" stroke-dasharray="{dash}" fill="none"/>"#).unwrap();
        }
    }
    for (i, r) in c.references.iter().enumerate() {
        let point = |f| match r.axis {
            SpecAxis::X => xy(pos(r.value), f),
            SpecAxis::Y => xy(f, val(r.value)),
        };
        rule(
            &mut out,
            point(0.),
            point(1.),
            &fg,
            if r.dashed { "7 5" } else { "none" },
        );
        text(
            &mut out,
            35. + 225. * i as f64,
            516.,
            15,
            "start",
            &short(&format!("{} {:?}={}", r.label, r.axis, tick(r.value)), 24),
        );
    }
    out.push_str("</svg>");
    Ok(out)
}
