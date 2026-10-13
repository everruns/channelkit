use crate::{Error, Result};
use serde::{Deserialize, Serialize};

pub const MAX_OUTPUT_BYTES: usize = 512 * 1024;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub id: String,
    pub label: String,
}
impl Button {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub title: String,
    pub body: String,
    pub actions: Vec<Button>,
}
impl Card {
    pub fn new(
        title: impl Into<String>,
        body: impl Into<String>,
        actions: Vec<Button>,
    ) -> Result<Self> {
        let card = Self {
            title: title.into(),
            body: body.into(),
            actions,
        };
        card.validate()?;
        Ok(card)
    }
    pub fn validate(&self) -> Result<()> {
        if self.title.is_empty()
            || self.title.len() > 1024
            || self.body.len() > MAX_OUTPUT_BYTES
            || self.actions.len() > 25
        {
            return Err(Error::InvalidInput("card bounds"));
        }
        let mut ids = std::collections::HashSet::new();
        for button in &self.actions {
            if button.id.is_empty()
                || button.id.len() > 200
                || button.label.is_empty()
                || button.label.len() > 200
                || !ids.insert(&button.id)
            {
                return Err(Error::InvalidInput("card action"));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Text(String),
    Markdown(String),
    Card(Card),
}
impl Content {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Text(t) | Self::Markdown(t) if t.is_empty() || t.len() > MAX_OUTPUT_BYTES => {
                Err(Error::InvalidInput("message length"))
            }
            Self::Card(c) => c.validate(),
            _ => Ok(()),
        }
    }
    pub fn text(&self) -> &str {
        match self {
            Self::Text(t) | Self::Markdown(t) => t,
            Self::Card(c) => &c.body,
        }
    }
}
impl From<String> for Content {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}
impl From<&str> for Content {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}
impl From<Card> for Content {
    fn from(value: Card) -> Self {
        Self::Card(value)
    }
}
/// Split on Unicode scalar boundaries; never produce an oversized chunk.
pub fn split_text(text: &str, max_chars: usize) -> Result<Vec<String>> {
    if text.len() > MAX_OUTPUT_BYTES || max_chars == 0 {
        return Err(Error::InvalidInput("split bounds"));
    }
    let mut result = Vec::new();
    let mut part = String::new();
    let mut count = 0;
    for ch in text.chars() {
        if count == max_chars {
            result.push(std::mem::take(&mut part));
            count = 0;
        }
        part.push(ch);
        count += 1;
    }
    if !part.is_empty() {
        result.push(part);
    }
    Ok(result)
}
#[macro_export]
macro_rules! card { (title: $title:expr, body: $body:expr, actions: [$($action:expr),* $(,)?] $(,)?) => { $crate::Card::new($title, $body, vec![$($action),*]) }; }
/// Expands to the same builder as ordinary registration. No implicit state or runtime.
#[macro_export]
macro_rules! channels {
    (adapters: [$($adapter:expr),+ $(,)?] $(, $field:ident: $value:expr)* $(,)?) => {{
        let builder = $crate::Channels::builder()$(.adapter($adapter))+;
        $crate::channels!(@fields builder; $($field: $value),*)
    }};
    (@fields $builder:expr;) => { $builder.build() };
    (@fields $builder:expr; data: $value:expr $(, $field:ident: $rest:expr)*) => { $crate::channels!(@fields $builder.data($value); $($field: $rest),*) };
    (@fields $builder:expr; state: $value:expr $(, $field:ident: $rest:expr)*) => { $crate::channels!(@fields $builder.state($value); $($field: $rest),*) };
    (@fields $builder:expr; $field:ident: $value:expr $(, $next:ident: $rest:expr)*) => { $crate::channels!(@fields $builder.$field($value); $($next: $rest),*) };
}
