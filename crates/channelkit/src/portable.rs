use crate::{
    Chart, ChartFormat, ChartKind, ChartSpec, Error, Result, SpecAxis, SpecKind, SpecOrientation,
    SpecReference, SpecSeries, SpecStack, SpecVersion, SpecX, SpecY, UiBlock, UiBuilder,
};

impl UiBuilder {
    /// Add a portable chart. The builder checks it when constructing the UI.
    pub fn plot(self, spec: ChartSpec) -> Self {
        self.block(UiBlock::Plot(spec))
    }
}

impl TryFrom<&Chart> for ChartSpec {
    type Error = Error;
    /// Convert a classic chart. Reject diverging stacks that would change meaning.
    fn try_from(c: &Chart) -> Result<Self> {
        c.validate()?;
        let kind = match c.kind {
            ChartKind::Line => SpecKind::Line,
            ChartKind::Area => SpecKind::Area,
            ChartKind::Bar | ChartKind::StackedBar => SpecKind::Bar,
            ChartKind::Sparkline => SpecKind::Sparkline,
            ChartKind::Gauge => SpecKind::Gauge,
            ChartKind::Donut => SpecKind::Donut,
        };
        let stack = if c.kind == ChartKind::StackedBar {
            if (0..c.labels.len()).any(|i| {
                c.series.iter().any(|s| s.values[i] < 0.)
                    && c.series.iter().any(|s| s.values[i] > 0.)
            }) {
                return Err(Error::InvalidInput("diverging stack"));
            }
            SpecStack::Normal
        } else {
            SpecStack::None
        };
        let unit = match &c.format {
            ChartFormat::Number => None,
            ChartFormat::Percent => (kind != SpecKind::Gauge).then(|| "%".into()),
            ChartFormat::Unit { unit } => Some(unit.clone()),
            ChartFormat::Currency { currency } => Some(currency.clone()),
        };
        Ok(Self {
            version: SpecVersion::V1,
            title: c.title.clone(),
            x: SpecX::Category {
                labels: c.labels.clone(),
            },
            y: SpecY {
                unit,
                ..Default::default()
            },
            orientation: SpecOrientation::Vertical,
            stack,
            references: c
                .threshold
                .into_iter()
                .map(|value| SpecReference {
                    axis: SpecAxis::Y,
                    value,
                    label: "Threshold".into(),
                    dashed: true,
                })
                .collect(),
            series: c
                .series
                .iter()
                .map(|s| SpecSeries {
                    kind,
                    name: s.name.clone(),
                    values: s.values.clone(),
                    lower: None,
                    markers: false,
                    dashed: false,
                })
                .collect(),
        })
    }
}
/// Resolved vertical domain and per-series sample intervals.
#[derive(Debug, PartialEq)]
pub struct PlotGeometry {
    pub domain: [f64; 2],
    pub ranges: Vec<Vec<[f64; 2]>>,
}
impl ChartSpec {
    /// Structural JSON Schema. Also call validate to check relationships and limits.
    pub fn schema() -> serde_json::Value {
        serde_json::json!(schemars::schema_for!(Self))
    }

    /// Validated value domain and [base, top] pairs in series and sample order.
    /// Returns an input error for invalid documents.
    pub fn geometry(&self) -> Result<PlotGeometry> {
        self.validate().map_err(Error::InvalidInput)?;
        Ok(PlotGeometry {
            domain: self.domain(),
            ranges: self.ranges(),
        })
    }

    /// Labels in original sample order, including the exact numeric positions.
    pub fn labels(&self) -> Vec<String> {
        match &self.x {
            SpecX::Category { labels } => labels.clone(),
            SpecX::Numeric { values } => values.iter().map(ToString::to_string).collect(),
        }
    }

    /// Text fallback with original samples, both band edges and references.
    /// Invalid documents return an input error.
    pub fn summary(&self) -> Result<String> {
        self.validate().map_err(Error::InvalidInput)?;
        let mut lines = vec![self.title.clone()];
        if let Some(y) = &self.y.title {
            lines.push(y.clone())
        }
        if self.stack == SpecStack::Percent {
            lines.push("Percent stack (raw values)".into());
        }
        let unit = if self.series[0].kind == SpecKind::Gauge {
            "%"
        } else {
            self.y.unit.as_deref().unwrap_or("")
        };
        for (i, label) in self.labels().iter().enumerate() {
            let row = self
                .series
                .iter()
                .map(|s| {
                    let lower = s
                        .lower
                        .as_ref()
                        .map(|l| format!("{}…", l[i]))
                        .unwrap_or_default();
                    format!("{} {lower}{}{unit}", s.name, s.values[i])
                })
                .collect::<Vec<_>>()
                .join(" · ");
            lines.push(format!("{label} · {row}"));
        }
        for r in &self.references {
            let suffix = match r.axis {
                SpecAxis::X => "",
                SpecAxis::Y if self.stack == SpecStack::Percent => "%",
                SpecAxis::Y => unit,
            };
            lines.push(format!("{} ({:?}) {}{suffix}", r.label, r.axis, r.value));
        }
        Ok(lines.join("\n"))
    }
}
