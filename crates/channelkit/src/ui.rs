//! Channel-neutral rich messages.
//!
//! Adapters may render a mixture of native controls and Markdown.
//! Text inside blocks is CommonMark-style Markdown limited to what chat providers
//! share: `**bold**`, `_italic_`, `` `code` ``, `[label](https://…)`, lists.
use crate::{Button, Error, MAX_OUTPUT_BYTES, Result, StepState, UiInput, UiStep, valid_id};
use serde::{Deserialize, Serialize};

/// Most blocks one rich message may carry, across all providers.
pub const MAX_UI_BLOCKS: usize = 100;
/// Most fields in one [`UiBlock::Fields`] row.
pub const MAX_UI_FIELDS: usize = 10;
/// Table bounds shared by providers with native tables.
pub const MAX_UI_TABLE_ROWS: usize = 100;
pub const MAX_UI_TABLE_COLUMNS: usize = 20;
/// Most buttons in one [`UiBlock::Actions`] row.
pub const MAX_UI_BUTTONS: usize = 25;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiField {
    pub label: String,
    /// Markdown.
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiColumn {
    pub title: String,
    #[serde(default)]
    pub align: Align,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiTable {
    pub columns: Vec<UiColumn>,
    /// Row-major Markdown cells; a short row is padded with empty cells.
    pub rows: Vec<Vec<String>>,
}

/// A link (`url`) or an action the host receives as an [`crate::ActionEvent`]
/// with this `id` and `value`. `confirm` asks the clicker first, showing the text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiButton {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub primary: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum UiBlock {
    Chart(crate::Chart),
    /// Portable ChartSpec v1, also supported by tuika-charts.
    Plot(crate::ChartSpec),
    /// Nonnegative integral observations with labels and a text equivalent.
    BarChart {
        title: String,
        #[schemars(length(min = 1, max = 32))]
        points: Vec<crate::UiPoint>,
    },
    Details {
        summary: String,
        text: String,
    },
    List(Vec<String>),
    Code(String),
    Quote(String),
    Badge(String),
    Callout(String),
    Metric(UiField),
    Progress {
        label: String,
        #[schemars(range(max = 100))]
        percent: u8,
    },
    Steps(Vec<UiStep>),
    Select {
        id: String,
        label: String,
        #[schemars(length(min = 1, max = 100))]
        options: Vec<Button>,
        #[serde(default)]
        multiple: bool,
    },
    Form {
        id: String,
        submit: String,
        #[schemars(length(min = 1, max = 20))]
        inputs: Vec<UiInput>,
    },
    /// Plain text title.
    Heading(String),
    /// Markdown paragraph(s).
    Text(String),
    /// Small, secondary Markdown line.
    Context(String),
    /// Label/value pairs drawn side by side where the provider can.
    Fields(Vec<UiField>),
    Table(UiTable),
    Divider,
    Image {
        url: String,
        alt: String,
    },
    Actions(Vec<UiButton>),
}

/// A rich message. Build with [`Ui::new`] so the fallback stays in step with the blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub blocks: Vec<UiBlock>,
    /// Markdown for providers, notifications and previews without native layout.
    pub fallback: String,
}

impl Ui {
    pub fn new(blocks: Vec<UiBlock>) -> Result<Self> {
        // Check table dimensions before Markdown expands ragged rows.
        if blocks.len() > MAX_UI_BLOCKS
            || blocks.iter().any(|block| match block {
                UiBlock::Chart(chart) => chart.validate().is_err(),
                UiBlock::Plot(spec) => spec.validate().is_err(),
                UiBlock::Table(table) => {
                    table.columns.len() > MAX_UI_TABLE_COLUMNS
                        || table.rows.len() > MAX_UI_TABLE_ROWS
                }
                _ => false,
            })
        {
            return Err(Error::InvalidInput("ui bounds"));
        }
        let ui = Self {
            fallback: markdown(&blocks),
            blocks,
        };
        ui.validate()?;
        Ok(ui)
    }

    pub fn validate(&self) -> Result<()> {
        if self.blocks.is_empty()
            || self.blocks.len() > MAX_UI_BLOCKS
            || self.fallback.trim().is_empty()
            || self.fallback.len() > MAX_OUTPUT_BYTES
        {
            return Err(Error::InvalidInput("ui bounds"));
        }
        let mut ids = std::collections::HashSet::new();
        for block in &self.blocks {
            match block {
                UiBlock::Chart(chart) => chart.validate()?,
                UiBlock::Plot(spec) => spec.validate().map_err(Error::InvalidInput)?,
                UiBlock::Select {
                    id, label, options, ..
                } => {
                    if !valid_id(id)
                        || !ids.insert(id)
                        || label.trim().is_empty()
                        || options.is_empty()
                        || options.len() > 100
                        || options.iter().any(|o| {
                            !valid_id(&o.id)
                                || !ids.insert(&o.id)
                                || o.label.trim().is_empty()
                                || o.label.len() > 200
                        })
                    {
                        return Err(Error::InvalidInput("ui select"));
                    }
                }
                UiBlock::Form { id, submit, inputs } => {
                    if !valid_id(id)
                        || !ids.insert(id)
                        || submit.trim().is_empty()
                        || inputs.is_empty()
                        || inputs.len() > 20
                        || inputs.iter().any(|i| {
                            !valid_id(&i.id)
                                || !ids.insert(&i.id)
                                || i.label.trim().is_empty()
                                || matches!(
                                    i.id.as_str(),
                                    "ck_kind"
                                        | "action_id"
                                        | "action"
                                        | "__proto__"
                                        | "constructor"
                                        | "prototype"
                                )
                        })
                    {
                        return Err(Error::InvalidInput("ui form"));
                    }
                }
                UiBlock::BarChart { title, points }
                    if title.trim().is_empty()
                        || points.is_empty()
                        || points.len() > 32
                        || points.iter().any(|p| p.label.trim().is_empty()) =>
                {
                    return Err(Error::InvalidInput("ui chart"));
                }
                UiBlock::Details { summary, text }
                    if summary.trim().is_empty() || text.trim().is_empty() =>
                {
                    return Err(Error::InvalidInput("ui details"));
                }
                UiBlock::List(items)
                    if items.is_empty()
                        || items.len() > 100
                        || items.iter().any(|i| i.trim().is_empty()) =>
                {
                    return Err(Error::InvalidInput("ui list"));
                }
                UiBlock::Steps(items)
                    if items.is_empty()
                        || items.len() > 100
                        || items.iter().any(|i| i.label.trim().is_empty()) =>
                {
                    return Err(Error::InvalidInput("ui steps"));
                }
                UiBlock::Progress { label, percent }
                    if *percent > 100 || label.trim().is_empty() =>
                {
                    return Err(Error::InvalidInput("ui progress"));
                }
                UiBlock::Metric(f) if f.label.trim().is_empty() || f.value.trim().is_empty() => {
                    return Err(Error::InvalidInput("ui metric"));
                }
                UiBlock::Code(text)
                | UiBlock::Quote(text)
                | UiBlock::Badge(text)
                | UiBlock::Callout(text)
                | UiBlock::Heading(text)
                | UiBlock::Text(text)
                | UiBlock::Context(text)
                    if text.trim().is_empty() =>
                {
                    return Err(Error::InvalidInput("ui text"));
                }
                UiBlock::Fields(fields)
                    if fields.is_empty()
                        || fields.len() > MAX_UI_FIELDS
                        || fields
                            .iter()
                            .any(|f| f.label.is_empty() || f.value.is_empty()) =>
                {
                    return Err(Error::InvalidInput("ui fields"));
                }
                UiBlock::Table(table)
                    if table.columns.is_empty()
                        || table.columns.len() > MAX_UI_TABLE_COLUMNS
                        || table.rows.len() > MAX_UI_TABLE_ROWS
                        || table.rows.iter().any(|row| row.len() > table.columns.len()) =>
                {
                    return Err(Error::InvalidInput("ui table"));
                }
                UiBlock::Image { url, alt } if !https(url) || alt.is_empty() => {
                    return Err(Error::InvalidInput("ui image"));
                }
                UiBlock::Actions(buttons) => {
                    if buttons.is_empty() || buttons.len() > MAX_UI_BUTTONS {
                        return Err(Error::InvalidInput("ui actions"));
                    }
                    for button in buttons {
                        if button.id.is_empty()
                            || button.id.len() > 200
                            || button.label.trim().is_empty()
                            || button.label.len() > 200
                            || button.value.as_ref().is_some_and(|v| v.len() > 2000)
                            || button.confirm.as_ref().is_some_and(|c| c.len() > 2000)
                            || button.url.as_ref().is_some_and(|u| !https(u))
                            || !ids.insert(&button.id)
                        {
                            return Err(Error::InvalidInput("ui action"));
                        }
                    }
                }
                _ => {}
            }
        }
        if self.fallback != markdown(&self.blocks) {
            return Err(Error::InvalidInput("ui fallback mismatch"));
        }
        Ok(())
    }
}

/// Absolute `https://host…` with no credentials, spaces or control characters.
/// Kept dependency-free: providers re-validate with their own URL rules.
fn https(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    link.len() <= 3000
        && !authority.is_empty()
        && !authority.contains('@')
        && !link.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// Markdown every Markdown-capable provider renders. Link buttons stay links;
/// action buttons are listed so a reader without buttons can still answer.
pub fn markdown(blocks: &[UiBlock]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        parts.push(match block {
            UiBlock::Chart(chart) => chart.summary().unwrap_or_default(),
            UiBlock::Plot(spec) => spec.summary().unwrap_or_default(),
            UiBlock::Code(text) => format!("```\n{text}\n```"),
            UiBlock::Quote(text) => format!("> {}", text.replace('\n', "\n> ")),
            UiBlock::Badge(text) => format!("**[{text}]**"),
            UiBlock::Callout(text) => format!("⚠ {text}"),
            UiBlock::List(items) => items
                .iter()
                .map(|i| format!("- {i}"))
                .collect::<Vec<_>>()
                .join("\n"),
            UiBlock::Details { summary, text } => format!("**{summary}**\n\n{text}"),
            UiBlock::BarChart { title, points } => {
                let peak = points.iter().map(|p| p.value).max().unwrap_or(0).max(1);
                let rows = points
                    .iter()
                    .map(|p| {
                        let width = (u64::from(p.value) * 12).div_ceil(u64::from(peak));
                        format!("{}: {} {}", p.label, "▰".repeat(width as usize), p.value)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("**{title}**\n{rows}")
            }
            UiBlock::Metric(f) => format!("**{}:** {}", f.label, f.value),
            UiBlock::Progress { label, percent } => format!("{label} · {percent}%"),
            UiBlock::Steps(items) => items
                .iter()
                .map(|i| {
                    format!(
                        "{} {}",
                        match i.state {
                            StepState::Pending => "○",
                            StepState::Running => "●",
                            StepState::Complete => "✓",
                            StepState::Failed => "✗",
                        },
                        i.label
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            UiBlock::Select { label, options, .. } => format!(
                "**{label}** · {}",
                options
                    .iter()
                    .map(|o| o.label.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ")
            ),
            UiBlock::Form { submit, inputs, .. } => format!(
                "**{submit}** · {}",
                inputs
                    .iter()
                    .map(|i| i.label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            UiBlock::Heading(text) => format!("**{}**", text.trim()),
            UiBlock::Text(text) => text.trim().to_owned(),
            UiBlock::Context(text) => format!("_{}_", text.trim()),
            UiBlock::Fields(fields) => fields
                .iter()
                .map(|f| format!("**{}:** {}", f.label, f.value))
                .collect::<Vec<_>>()
                .join(" · "),
            UiBlock::Table(table) => {
                let mut lines = vec![
                    format!(
                        "| {} |",
                        table
                            .columns
                            .iter()
                            .map(|c| cell(&c.title))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    ),
                    format!(
                        "|{}|",
                        table
                            .columns
                            .iter()
                            .map(|c| match c.align {
                                Align::Left => " --- ",
                                Align::Center => " :---: ",
                                Align::Right => " ---: ",
                            })
                            .collect::<Vec<_>>()
                            .join("|")
                    ),
                ];
                for row in &table.rows {
                    let cells = (0..table.columns.len())
                        .map(|i| cell(row.get(i).map_or("", String::as_str)))
                        .collect::<Vec<_>>();
                    lines.push(format!("| {} |", cells.join(" | ")));
                }
                lines.join("\n")
            }
            UiBlock::Divider => "---".into(),
            UiBlock::Image { url, alt } => format!("[{alt}]({url})"),
            UiBlock::Actions(buttons) => buttons
                .iter()
                .map(|b| match &b.url {
                    Some(url) => format!("[{}]({url})", b.label),
                    None => format!("**{}**", b.label),
                })
                .collect::<Vec<_>>()
                .join(" · "),
        });
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}
