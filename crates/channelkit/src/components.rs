//! Generated UI wire format and host-owned snapshots.
use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Pending,
    Running,
    Complete,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiPoint {
    pub label: String,
    pub value: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiStep {
    pub label: String,
    pub state: StepState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Text,
    Number,
    Date,
    Time,
    Checkbox,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiInput {
    pub id: String,
    pub label: String,
    pub kind: InputKind,
    #[serde(default)]
    pub required: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiNode {
    pub id: String,
    pub block: UiBlock,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub enum UiVersion {
    #[serde(rename = "1")]
    V1,
}

/// Model input. Only blocks cross the trust boundary. The library derives preview text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiDocument {
    pub version: UiVersion,
    #[serde(default)]
    pub revision: u32,
    #[schemars(length(min = 1, max = 100))]
    pub blocks: Vec<UiNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum UiPatch {
    Replace(UiNode),
    Remove(String),
    Append(UiNode),
}

impl UiDocument {
    pub fn schema() -> serde_json::Value {
        serde_json::json!(schemars::schema_for!(Self))
    }
    /// Narrow model choices to controls available on a channel. Web assumes with_ui().
    /// Always plan the actual message too, since combinations and size limits vary.
    pub fn schema_for(provider: Provider) -> serde_json::Value {
        use Provider::*;
        let mut schema = Self::schema();
        let controls = matches!(provider, Slack | Discord | Teams | Whatsapp | Web);
        let forms = matches!(provider, Teams | Web);
        if let Some(variants) = schema["$defs"]["UiBlock"]["oneOf"].as_array_mut() {
            variants.retain(|variant| match variant["required"][0].as_str() {
                Some("form") => forms,
                Some("actions" | "select") => controls,
                _ => true,
            });
            for variant in variants {
                if variant["required"][0] == "select" {
                    let select = &mut variant["properties"]["select"]["properties"];
                    select["options"]["maxItems"] = serde_json::json!(match provider {
                        Whatsapp => 10,
                        Discord => 25,
                        _ => 100,
                    });
                    if provider == Whatsapp {
                        select["multiple"]["const"] = false.into();
                    }
                }
            }
        }
        if !matches!(provider, Slack | Web) {
            let props = &mut schema["$defs"]["UiButton"]["properties"];
            props["confirm"] = false.into();
            props["value"] = false.into();
        }
        schema
    }
    /// Reject unknown properties, excessive input and invalid components.
    pub fn parse(input: &str) -> Result<Self> {
        if input.len() > MAX_OUTPUT_BYTES {
            return Err(Error::Capacity("UI document"));
        }
        let doc: Self =
            serde_json::from_str(input).map_err(|_| Error::InvalidInput("UI document JSON"))?;
        doc.render()?;
        Ok(doc)
    }
    pub fn render(&self) -> Result<Ui> {
        let mut ids = HashSet::new();
        if self.blocks.len() > MAX_UI_BLOCKS
            || self
                .blocks
                .iter()
                .any(|n| !valid_id(&n.id) || !ids.insert(&n.id))
        {
            return Err(Error::InvalidInput("UI node IDs"));
        }
        Ui::new(self.blocks.iter().map(|n| n.block.clone()).collect())
    }
    /// Apply an atomic batch to a local snapshot. Hosts must also compare revisions in storage.
    pub fn patch(&mut self, expected: u32, changes: Vec<UiPatch>) -> Result<Ui> {
        if expected != self.revision || changes.is_empty() || changes.len() > MAX_UI_BLOCKS {
            return Err(Error::InvalidInput("UI revision or patch count"));
        }
        let mut next = self.clone();
        for change in changes {
            match change {
                UiPatch::Append(node) => next.blocks.push(node),
                UiPatch::Replace(node) => {
                    let index = next.index(&node.id)?;
                    next.blocks[index] = node;
                }
                UiPatch::Remove(id) => {
                    let index = next.index(&id)?;
                    next.blocks.remove(index);
                }
            }
        }
        next.revision = expected
            .checked_add(1)
            .ok_or(Error::Capacity("UI revision"))?;
        let ui = next.render()?;
        *self = next;
        Ok(ui)
    }
    fn index(&self, id: &str) -> Result<usize> {
        self.blocks
            .iter()
            .position(|n| n.id == id)
            .ok_or(Error::InvalidInput("unknown UI node"))
    }
}
pub(crate) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

#[derive(Default)]
pub struct UiBuilder(Vec<UiBlock>);
impl UiBuilder {
    pub fn block(mut self, b: UiBlock) -> Self {
        self.0.push(b);
        self
    }
    pub fn heading(self, s: impl Into<String>) -> Self {
        self.block(UiBlock::Heading(s.into()))
    }
    pub fn text(self, s: impl Into<String>) -> Self {
        self.block(UiBlock::Text(s.into()))
    }
    pub fn metric(self, label: impl Into<String>, value: impl ToString) -> Self {
        self.block(UiBlock::Metric(UiField {
            label: label.into(),
            value: value.to_string(),
        }))
    }
    pub fn progress(self, label: impl Into<String>, percent: u8) -> Self {
        self.block(UiBlock::Progress {
            label: label.into(),
            percent,
        })
    }
    pub fn steps(self, steps: Vec<UiStep>) -> Self {
        self.block(UiBlock::Steps(steps))
    }
    pub fn select(
        self,
        id: impl Into<String>,
        label: impl Into<String>,
        options: impl Into<Vec<Button>>,
        multiple: bool,
    ) -> Self {
        self.block(UiBlock::Select {
            id: id.into(),
            label: label.into(),
            options: options.into(),
            multiple,
        })
    }
    pub fn form(
        self,
        id: impl Into<String>,
        submit: impl Into<String>,
        inputs: impl Into<Vec<UiInput>>,
    ) -> Self {
        self.block(UiBlock::Form {
            id: id.into(),
            submit: submit.into(),
            inputs: inputs.into(),
        })
    }
    /// Present a decision. The host must still authorize the selected operation.
    pub fn approval(
        self,
        question: impl Into<String>,
        approve: impl Into<String>,
        reject: impl Into<String>,
    ) -> Self {
        self.text(question).actions([
            UiButton::primary(approve, "Approve"),
            UiButton::new(reject, "Reject"),
        ])
    }
    pub fn details(self, summary: impl Into<String>, text: impl Into<String>) -> Self {
        self.block(UiBlock::Details {
            summary: summary.into(),
            text: text.into(),
        })
    }
    pub fn bar_chart(self, title: impl Into<String>, points: impl Into<Vec<UiPoint>>) -> Self {
        self.block(UiBlock::BarChart {
            title: title.into(),
            points: points.into(),
        })
    }
    pub fn warning(self, s: impl Into<String>) -> Self {
        self.block(UiBlock::Callout(s.into()))
    }
    pub fn divider(self) -> Self {
        self.block(UiBlock::Divider)
    }
    pub fn actions(self, buttons: impl Into<Vec<UiButton>>) -> Self {
        self.block(UiBlock::Actions(buttons.into()))
    }
    pub fn build(self) -> Result<Ui> {
        Ui::new(self.0)
    }
}
impl UiButton {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            primary: false,
            value: None,
            url: None,
            confirm: None,
        }
    }
    pub fn primary(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            primary: true,
            ..Self::new(id, label)
        }
    }
}

/// A checked submission still requires actor, message and authorization checks by the host.
#[derive(PartialEq, Serialize)]
pub enum UiSubmission {
    Button(String),
    Choice {
        id: String,
        values: Vec<String>,
    },
    Form {
        id: String,
        values: BTreeMap<String, String>,
    },
}
impl Ui {
    pub fn builder() -> UiBuilder {
        UiBuilder::default()
    }
    pub fn interactive(&self) -> bool {
        self.blocks.iter().any(UiBlock::interactive)
    }
    /// Validate values against this snapshot after the host verifies actor and message.
    pub fn submission(&self, event: &ActionEvent) -> Result<UiSubmission> {
        self.validate()?;
        let invalid = Error::InvalidInput("UI submission");
        if event.value.len() > MAX_OUTPUT_BYTES {
            return Err(invalid);
        }
        for block in &self.blocks {
            match block {
                UiBlock::Actions(a) if a.iter().any(|b| b.url.is_none() && b.id == event.id) => {
                    return Ok(UiSubmission::Button(event.id.clone()));
                }
                UiBlock::Select {
                    id,
                    options,
                    multiple,
                    ..
                } => {
                    let values: Vec<String> = if event.conversation.provider == Provider::Whatsapp
                        && options.iter().any(|o| o.id == event.id)
                    {
                        vec![event.id.clone()]
                    } else if id != &event.id {
                        continue;
                    } else if *multiple || event.conversation.provider == Provider::Discord {
                        serde_json::from_str(&event.value)
                            .map_err(|_| Error::InvalidInput("UI selection"))?
                    } else {
                        vec![event.value.clone()]
                    };
                    let mut seen = HashSet::new();
                    if values.len() > options.len()
                        || values.is_empty()
                        || (!multiple && values.len() != 1)
                        || values
                            .iter()
                            .any(|v| !seen.insert(v) || !options.iter().any(|o| o.id == *v))
                    {
                        return Err(invalid);
                    }
                    return Ok(UiSubmission::Choice {
                        id: id.clone(),
                        values,
                    });
                }
                UiBlock::Form { id, inputs, .. } if id == &event.id => {
                    let values: BTreeMap<String, String> = serde_json::from_str(&event.value)
                        .map_err(|_| Error::InvalidInput("UI form values"))?;
                    if values.keys().any(|k| !inputs.iter().any(|i| &i.id == k))
                        || inputs
                            .iter()
                            .any(|i| !i.accepts(values.get(&i.id).map_or("", String::as_str)))
                    {
                        return Err(invalid);
                    }
                    return Ok(UiSubmission::Form {
                        id: id.clone(),
                        values,
                    });
                }
                _ => {}
            }
        }
        Err(invalid)
    }
}
impl UiInput {
    fn accepts(&self, s: &str) -> bool {
        if s.trim().is_empty() {
            return !self.required;
        }
        match self.kind {
            InputKind::Text => s.len() <= 4000,
            InputKind::Number => s.parse::<f64>().is_ok_and(f64::is_finite),
            InputKind::Checkbox => s == "true" || (!self.required && s == "false"),
            InputKind::Time => {
                s.len() == 5
                    && s.as_bytes()[2] == b':'
                    && s.split(':').zip([24, 60]).all(|(n, max)| {
                        n.len() == 2
                            && n.bytes().all(|b| b.is_ascii_digit())
                            && n.parse::<u8>().is_ok_and(|v| v < max)
                    })
            }
            InputKind::Date => {
                if s.len() != 10
                    || !s.bytes().enumerate().all(|(p, b)| {
                        if p == 4 || p == 7 {
                            b == b'-'
                        } else {
                            b.is_ascii_digit()
                        }
                    })
                {
                    return false;
                }
                let y = s[..4].parse::<u32>().unwrap_or_default();
                let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
                let days = match &s[5..7] {
                    "02" => 28 + u8::from(leap),
                    "04" | "06" | "09" | "11" => 30,
                    "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
                    _ => 0,
                };
                y > 0 && s[8..].parse::<u8>().is_ok_and(|d| d > 0 && d <= days)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum UiSupport {
    Native,
    Emulated,
    TextFallback,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiPolicy {
    BestEffort,
    RequireInteractive,
    RequireNative,
    TextOnly,
}
/// One entry per source block, in order. This does not predict remote acceptance.
#[derive(Debug, Serialize)]
pub struct UiPlan {
    pub blocks: Vec<UiSupport>,
    pub interactions_preserved: bool,
}
impl UiPlan {
    pub fn new(ui: &Ui, classify: impl FnMut(&UiBlock) -> UiSupport) -> Result<Self> {
        ui.validate()?;
        let blocks: Vec<_> = ui.blocks.iter().map(classify).collect();
        let interactions_preserved =
            ui.blocks.iter().zip(&blocks).all(|(b, s)| {
                !b.interactive() || matches!(s, UiSupport::Native | UiSupport::Emulated)
            });
        Ok(Self {
            blocks,
            interactions_preserved,
        })
    }
    pub fn check(&self, policy: UiPolicy) -> Result<()> {
        if policy != UiPolicy::TextOnly
            && (self.blocks.contains(&UiSupport::Unsupported)
                || policy == UiPolicy::RequireInteractive && !self.interactions_preserved
                || policy == UiPolicy::RequireNative
                    && self.blocks.iter().any(|s| *s != UiSupport::Native))
        {
            return Err(Error::Unsupported("UI rendering policy"));
        }
        Ok(())
    }
}
impl UiBlock {
    pub fn interactive(&self) -> bool {
        matches!(self, Self::Select { .. } | Self::Form { .. })
            || matches!(self,Self::Actions(a) if a.iter().any(|b|b.url.is_none()))
    }
    pub fn markdown(&self) -> String {
        markdown(std::slice::from_ref(self))
    }
}
