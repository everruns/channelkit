//! Declarative charts. No renderer, scripts, remote sources or upload instructions in model input.
use crate::{Error, Result, Ui, UiBlock, UiBuilder, UiDocument, UiNode, UiPatch};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    Line,
    Area,
    Bar,
    StackedBar,
    Donut,
    Sparkline,
    Gauge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChartSeries {
    #[schemars(length(min = 1, max = 40))]
    pub name: String,
    #[schemars(length(min = 1, max = 64))]
    pub values: Vec<f64>,
}

/// Percent values are percentage points (e.g. 75 means 75%).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChartFormat {
    #[default]
    Number,
    Percent,
    Currency {
        currency: String,
    },
    Unit {
        unit: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    #[serde(rename = "type")]
    pub kind: ChartKind,
    #[schemars(length(min = 1, max = 100))]
    pub title: String,
    #[schemars(length(min = 1, max = 64))]
    pub labels: Vec<String>,
    #[schemars(length(min = 1, max = 6))]
    pub series: Vec<ChartSeries>,
    #[serde(default)]
    pub format: ChartFormat,
    /// An optional reference line on Cartesian charts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

fn label(s: &str, n: usize) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= n
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'))
}
fn number(v: f64) -> bool {
    v.is_finite() && v.abs() <= 1e12 && (v == 0.0 || v.abs() >= 1e-12)
}

impl Chart {
    /// Start a chart and add series in label order. Call validate before standalone use.
    pub fn new(
        kind: ChartKind,
        title: impl Into<String>,
        labels: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            kind,
            title: title.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            series: vec![],
            format: ChartFormat::Number,
            threshold: None,
        }
    }
    pub fn series(
        mut self,
        name: impl Into<String>,
        values: impl IntoIterator<Item = impl Into<f64>>,
    ) -> Self {
        self.series.push(ChartSeries {
            name: name.into(),
            values: values.into_iter().map(Into::into).collect(),
        });
        self
    }
    pub fn format(mut self, format: ChartFormat) -> Self {
        self.format = format;
        self
    }
    pub fn threshold(mut self, value: f64) -> Self {
        self.threshold = Some(value);
        self
    }

    /// Checks dimensions, finite numeric ranges, unique labels and kind-specific constraints.
    pub fn validate(&self) -> Result<()> {
        use ChartKind::*;
        let mut names = HashSet::new();
        let mut labels = HashSet::new();
        if !(1..=64).contains(&self.labels.len())
            || !(1..=6).contains(&self.series.len())
            || !label(&self.title, 100)
            || self
                .labels
                .iter()
                .any(|l| !label(l, 40) || !labels.insert(l))
            || self.series.iter().any(|s| {
                !label(&s.name, 40)
                    || !names.insert(&s.name)
                    || s.values.len() != self.labels.len()
                    || s.values.iter().any(|v| !number(*v))
            })
        {
            return Err(Error::InvalidInput("chart labels, series or values"));
        }
        if self
            .threshold
            .is_some_and(|v| !number(v) || matches!(self.kind, Donut | Gauge | Sparkline))
            || match &self.format {
                ChartFormat::Currency { currency } => {
                    currency.len() != 3 || !currency.bytes().all(|c| c.is_ascii_uppercase())
                }
                ChartFormat::Unit { unit } => !label(unit, 12),
                _ => false,
            }
        {
            return Err(Error::InvalidInput("chart format or threshold"));
        }
        let values = &self.series[0].values;
        match self.kind {
            Donut
                if self.series.len() != 1
                    || values.len() > 8
                    || values.iter().any(|v| *v < 0.)
                    || values.iter().all(|v| *v == 0.) =>
            {
                Err(Error::InvalidInput("donut slices"))
            }
            Gauge
                if self.series.len() != 1
                    || values.len() != 1
                    || !(0.0..=100.).contains(&values[0])
                    || !matches!(self.format, ChartFormat::Percent | ChartFormat::Number) =>
            {
                Err(Error::InvalidInput("gauge requires one percentage"))
            }
            Line | Area | Sparkline if values.len() < 2 => {
                Err(Error::InvalidInput("chart needs two samples"))
            }
            Sparkline if self.series.len() != 1 => {
                Err(Error::InvalidInput("sparkline requires one series"))
            }
            _ => Ok(()),
        }
    }

    pub fn display_value(&self, value: f64) -> String {
        match &self.format {
            ChartFormat::Percent => format!("{value}%"),
            ChartFormat::Currency { currency } => format!("{currency} {value}"),
            ChartFormat::Unit { unit } => format!("{value} {unit}"),
            ChartFormat::Number if self.kind == ChartKind::Gauge => format!("{value}%"),
            ChartFormat::Number => value.to_string(),
        }
    }

    /// Compact text equivalent. Each trend is scaled independently.
    pub fn summary(&self) -> Result<String> {
        self.validate()?;
        let mut lines = vec![self.title.clone()];
        if self.kind == ChartKind::Donut {
            for (label, value) in self.labels.iter().zip(&self.series[0].values) {
                lines.push(format!("{label}: {}", self.display_value(*value)));
            }
        } else {
            for series in &self.series {
                let values = &series.values;
                let last = values.len() - 1;
                if last == 0 {
                    lines.push(format!(
                        "{} · {}: {}",
                        series.name,
                        self.labels[0],
                        self.display_value(values[0])
                    ));
                    continue;
                }
                let min = values.iter().copied().fold(f64::INFINITY, f64::min);
                let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let trend: String = values
                    .iter()
                    .map(|v| {
                        let index = if min == max {
                            3
                        } else {
                            ((v - min) / (max - min) * 7.).round() as usize
                        };
                        ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][index]
                    })
                    .collect();
                lines.push(format!(
                    "{} {trend} · {} {} → {} {}",
                    series.name,
                    self.labels[0],
                    self.display_value(values[0]),
                    self.labels[last],
                    self.display_value(values[last])
                ));
            }
        }
        if let Some(t) = self.threshold {
            lines.push(format!("Threshold: {}", self.display_value(t)))
        }
        Ok(lines.join("\n"))
    }

    /// Full data alternative for Markdown clients, including intermediate values.
    pub fn markdown_table(&self) -> Result<String> {
        self.validate()?;
        let escape = |text: &str| text.replace('\\', "\\\\").replace('|', "\\|");
        let mut lines = vec![
            self.title.clone(),
            String::new(),
            format!(
                "| Label | {} |",
                self.series
                    .iter()
                    .map(|s| escape(&s.name))
                    .collect::<Vec<_>>()
                    .join(" | ")
            ),
            format!("| --- |{}", " ---: |".repeat(self.series.len())),
        ];
        for (i, label) in self.labels.iter().enumerate() {
            lines.push(format!(
                "| {} | {} |",
                escape(label),
                self.series
                    .iter()
                    .map(|s| escape(&self.display_value(s.values[i])))
                    .collect::<Vec<_>>()
                    .join(" | ")
            ));
        }
        if let Some(v) = self.threshold {
            lines.push(format!("\nThreshold: {}", self.display_value(v)))
        }
        Ok(lines.join("\n"))
    }
}
impl UiBuilder {
    pub fn chart(self, chart: Chart) -> Self {
        self.block(UiBlock::Chart(chart))
    }
    pub fn line_chart(
        self,
        title: impl Into<String>,
        labels: impl IntoIterator<Item = impl Into<String>>,
        values: impl IntoIterator<Item = impl Into<f64>>,
    ) -> Self {
        self.chart(Chart::new(ChartKind::Line, title, labels).series("Value", values))
    }
    pub fn donut_chart<T: Into<String>, V: Into<f64>>(
        self,
        title: impl Into<String>,
        points: impl IntoIterator<Item = (T, V)>,
    ) -> Self {
        let (labels, values): (Vec<_>, Vec<_>) = points.into_iter().unzip();
        self.chart(Chart::new(ChartKind::Donut, title, labels).series("Value", values))
    }
}
impl UiDocument {
    /// Replace a chart in a host snapshot. Reject stale revisions and non-chart targets.
    pub fn update_chart(&mut self, expected: u32, id: &str, chart: Chart) -> Result<Ui> {
        if !self
            .blocks
            .iter()
            .any(|n| n.id == id && matches!(n.block, UiBlock::Chart(_) | UiBlock::BarChart { .. }))
        {
            return Err(Error::InvalidInput("chart node"));
        }
        self.patch(
            expected,
            vec![UiPatch::Replace(UiNode {
                id: id.into(),
                block: UiBlock::Chart(chart),
            })],
        )
    }
}
