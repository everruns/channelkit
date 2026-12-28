//! Native Block Kit for [`channelkit::Ui`].
//!
//! Decision: a rich message either fits Slack's block rules whole, or it is sent
//! as its Markdown fallback before any write. Nothing is truncated, and a definite
//! `invalid_blocks` refusal of the native form permits exactly one Markdown send.
use super::{Slack, messages::markdown_payloads};
use channelkit::{
    Adapter, Align, ConversationKey, Error, MessageRef, Receipt, ReceiptObserver, Result, Ui,
    UiBlock, UiButton,
};
use serde_json::{Value, json};

use crate::SlackPostOptions;

const MAX_BLOCKS: usize = 50;
const MAX_MARKDOWN_TOTAL: usize = 12_000;
const MAX_TABLE_ROWS: usize = 100;
const MAX_TABLE_COLUMNS: usize = 20;

/// Inline Markdown pieces shared by `mrkdwn` text and rich-text table cells.
#[derive(Debug, PartialEq)]
enum Inline {
    Text {
        text: String,
        bold: bool,
        code: bool,
    },
    Link {
        url: String,
        text: String,
    },
}

fn https(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|parsed| {
        url.len() <= 3000
            && parsed.scheme() == "https"
            && parsed.host_str().is_some()
            && parsed.username().is_empty()
            && parsed.password().is_none()
    })
}

/// `**bold**`, `` `code` `` and `[label](https://…)`; anything else stays literal.
fn inlines(source: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut bold = false;
    let flush = |out: &mut Vec<Inline>, text: &mut String, bold: bool| {
        if !text.is_empty() {
            out.push(Inline::Text {
                text: std::mem::take(text),
                bold,
                code: false,
            });
        }
    };
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**") {
            flush(&mut out, &mut text, bold);
            bold = !bold;
            rest = after;
            continue;
        }
        if ch == '`'
            && let Some(end) = rest[1..].find('`')
            && end > 0
        {
            flush(&mut out, &mut text, bold);
            out.push(Inline::Text {
                text: rest[1..=end].to_owned(),
                bold,
                code: true,
            });
            rest = &rest[end + 2..];
            continue;
        }
        if ch == '['
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            let label = &rest[1..close];
            let url = &rest[close + 2..close + 2 + end];
            if !label.is_empty() && !label.contains('[') && https(url) {
                flush(&mut out, &mut text, bold);
                out.push(Inline::Link {
                    url: url.to_owned(),
                    text: label.to_owned(),
                });
                rest = &rest[close + 3 + end..];
                continue;
            }
        }
        text.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut out, &mut text, bold);
    out
}

/// Escape control characters, keeping user and channel references (`<@U1>`,
/// `<#C1>`) so a host's mentions still notify. `<!…>` broadcasts are escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if ch == '<'
            && let Some(end) = rest.find('>')
            && reference(&rest[1..end])
        {
            out.push_str(&rest[..=end]);
            rest = &rest[end + 1..];
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
        rest = &rest[ch.len_utf8()..];
    }
    out
}

fn reference(inner: &str) -> bool {
    let id = inner.split('|').next().unwrap_or_default();
    let Some(id) = id.strip_prefix('@').or_else(|| id.strip_prefix('#')) else {
        return false;
    };
    (2..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !inner.contains(['<', '>'])
}

/// Slack `mrkdwn` from the shared inline Markdown subset.
pub(crate) fn mrkdwn(source: &str) -> String {
    inlines(source)
        .into_iter()
        .map(|inline| match inline {
            Inline::Text {
                text, code: true, ..
            } => format!("`{}`", escape(&text)),
            Inline::Text {
                text, bold: true, ..
            } if !text.trim().is_empty() => {
                let trimmed = text.trim();
                let lead = &text[..text.len() - text.trim_start().len()];
                let tail = &text[text.trim_end().len()..];
                format!("{lead}*{}*{tail}", escape(trimmed))
            }
            Inline::Text { text, .. } => escape(&text),
            Inline::Link { url, text } => format!("<{}|{}>", escape(&url), escape(&text)),
        })
        .collect()
}

fn cell(source: &str) -> Value {
    let parts = inlines(source);
    let plain = parts.iter().all(|p| {
        matches!(
            p,
            Inline::Text {
                bold: false,
                code: false,
                ..
            }
        )
    });
    if plain {
        let text = source.trim();
        return json!({"type":"raw_text","text": if text.is_empty() { " " } else { text }});
    }
    let elements = parts
        .into_iter()
        .map(|inline| match inline {
            Inline::Text { text, bold, code } => {
                let mut element = json!({"type":"text","text":text});
                if bold || code {
                    element["style"] = json!({"bold":bold,"code":code});
                }
                element
            }
            Inline::Link { url, text } => json!({"type":"link","url":url,"text":text}),
        })
        .collect::<Vec<_>>();
    json!({"type":"rich_text","elements":[{"type":"rich_text_section","elements":elements}]})
}

fn button(button: &UiButton) -> Option<Value> {
    if button.id.len() > 255
        || button.label.chars().count() > 75
        || button.value.as_ref().is_some_and(|v| v.len() > 2000)
        || button.url.as_ref().is_some_and(|u| !https(u))
        || button
            .confirm
            .as_ref()
            .is_some_and(|c| c.chars().count() > 300)
    {
        return None;
    }
    let mut element = json!({"type":"button","action_id":button.id,"text":{"type":"plain_text","text":button.label}});
    if let Some(value) = &button.value {
        element["value"] = json!(value);
    }
    if let Some(url) = &button.url {
        element["url"] = json!(url);
    }
    if button.primary {
        element["style"] = json!("primary");
    }
    if let Some(confirm) = &button.confirm {
        element["confirm"] = json!({
            "title":{"type":"plain_text","text":"Send this?"},
            "text":{"type":"plain_text","text":confirm},
            "confirm":{"type":"plain_text","text":"Send"},
            "deny":{"type":"plain_text","text":"Cancel"}
        });
    }
    Some(element)
}

/// The native Block Kit form, or `None` when any block exceeds Slack's rules.
pub(crate) fn native(ui: &Ui) -> Option<Value> {
    let mut blocks = Vec::new();
    let mut markdown_total = 0;
    let mut table_used = false;
    for block in &ui.blocks {
        match block {
            UiBlock::Heading(text) => {
                if text.chars().count() > 150 {
                    return None;
                }
                blocks
                    .push(json!({"type":"header","text":{"type":"plain_text","text":text.trim()}}));
            }
            UiBlock::Text(text) => {
                markdown_total += text.chars().count();
                blocks.push(json!({"type":"markdown","text":text}));
            }
            UiBlock::Context(text) => {
                let text = mrkdwn(text);
                if text.chars().count() > 3000 {
                    return None;
                }
                blocks.push(json!({"type":"context","elements":[{"type":"mrkdwn","text":text}]}));
            }
            UiBlock::Fields(fields) => {
                let fields = fields
                    .iter()
                    .map(|f| format!("*{}*\n{}", escape(&f.label), mrkdwn(&f.value)))
                    .collect::<Vec<_>>();
                if fields.len() > 10 || fields.iter().any(|f| f.chars().count() > 2000) {
                    return None;
                }
                blocks.push(json!({"type":"section","fields":fields.iter().map(|f| json!({"type":"mrkdwn","text":f})).collect::<Vec<_>>()}));
            }
            UiBlock::Table(table) => {
                // Slack draws one table per message; later ones use Markdown.
                if table_used {
                    let text = channelkit::markdown(std::slice::from_ref(block));
                    markdown_total += text.chars().count();
                    blocks.push(json!({"type":"markdown","text":text}));
                    continue;
                }
                if table.columns.len() > MAX_TABLE_COLUMNS || table.rows.len() + 1 > MAX_TABLE_ROWS
                {
                    return None;
                }
                table_used = true;
                let width = table.columns.len();
                let mut rows = vec![
                    table
                        .columns
                        .iter()
                        .map(|c| cell(&format!("**{}**", c.title)))
                        .collect::<Vec<_>>(),
                ];
                for row in &table.rows {
                    rows.push(
                        (0..width)
                            .map(|i| cell(row.get(i).map_or("", String::as_str)))
                            .collect(),
                    );
                }
                let settings = table
                    .columns
                    .iter()
                    .map(|c| {
                        json!({"is_wrapped":true,"align":match c.align {
                            Align::Left => "left",
                            Align::Center => "center",
                            Align::Right => "right",
                        }})
                    })
                    .collect::<Vec<_>>();
                blocks.push(json!({"type":"table","column_settings":settings,"rows":rows}));
            }
            UiBlock::Divider => blocks.push(json!({"type":"divider"})),
            UiBlock::Image { url, alt } => {
                if !https(url) || alt.chars().count() > 2000 {
                    return None;
                }
                blocks.push(json!({"type":"image","image_url":url,"alt_text":alt}));
            }
            UiBlock::Select {
                id,
                label,
                options,
                multiple,
            } => {
                if label.chars().count() > 150
                    || options.iter().any(|o| o.label.chars().count() > 75)
                {
                    return None;
                }
                let kind = if *multiple {
                    "multi_static_select"
                } else {
                    "static_select"
                };
                let options = options
                    .iter()
                    .map(|o| json!({"text":{"type":"plain_text","text":o.label},"value":o.id}))
                    .collect::<Vec<_>>();
                blocks.push(json!({"type":"actions","elements":[{"type":kind,"action_id":id,"placeholder":{"type":"plain_text","text":label},"options":options}]}));
            }
            UiBlock::Form { .. } => return None,
            UiBlock::Actions(buttons) => {
                let elements = buttons.iter().map(button).collect::<Option<Vec<_>>>()?;
                if elements.len() > 25 {
                    return None;
                }
                blocks.push(json!({"type":"actions","elements":elements}));
            }
            _ => {
                let text = block.markdown();
                markdown_total += text.chars().count();
                blocks.push(json!({"type":"markdown","text":text}));
            }
        }
    }
    if blocks.len() > MAX_BLOCKS || markdown_total > MAX_MARKDOWN_TOTAL {
        return None;
    }
    let text = ui.fallback.chars().take(3000).collect::<String>();
    Some(json!({"text":text,"blocks":blocks}))
}

/// Payloads for one rich message: native when it fits, else Markdown parts.
pub fn ui_payloads(ui: &Ui) -> Result<Vec<Value>> {
    ui.validate()?;
    match native(ui) {
        Some(payload) => Ok(vec![payload]),
        None => markdown_payloads(&ui.fallback),
    }
}

impl Slack {
    /// Post a rich message. Mentions and broadcast words are the host's to
    /// neutralize before building the [`Ui`]; nothing here rewrites them.
    pub async fn post_ui(
        &self,
        target: &ConversationKey,
        ui: &Ui,
        options: &SlackPostOptions,
        observer: Option<&dyn ReceiptObserver>,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        let payloads = ui_payloads(ui)?;
        let native = payloads.len() == 1 && payloads[0]["blocks"][0]["type"] != "markdown";
        match self
            .post_payloads(target, payloads, options, observer)
            .await
        {
            // One native payload was definitely refused, so nothing was posted.
            Err(Error::Rejected { code }) if native && code == "invalid_blocks" => {
                self.post_payloads(target, markdown_payloads(&ui.fallback)?, options, observer)
                    .await
            }
            result => result,
        }
    }

    /// Replace a posted message's buttons with a note, e.g. who chose what.
    /// Reads the message back so the rest of its blocks stay exactly as posted.
    pub async fn settle_actions(&self, reference: &MessageRef, note: &str) -> Result<()> {
        self.check_scope(&reference.conversation)?;
        if note.trim().is_empty() || note.chars().count() > 3000 {
            return Err(Error::InvalidInput("Slack settle note"));
        }
        let conversation = &reference.conversation;
        let (method, mut payload) = match &conversation.thread {
            Some(thread) => (
                "conversations.replies",
                json!({"channel":conversation.channel,"ts":thread}),
            ),
            None => (
                "conversations.history",
                json!({"channel":conversation.channel}),
            ),
        };
        payload["latest"] = json!(reference.id);
        payload["inclusive"] = json!(true);
        payload["limit"] = json!(1);
        let response = self.api_call(method, payload, false).await?;
        let message = response["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|m| m["ts"] == reference.id.as_str())
            .ok_or(Error::InvalidResponse)?;
        let mut blocks = message["blocks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|b| b["type"] != "actions")
            .collect::<Vec<_>>();
        blocks.push(json!({"type":"context","elements":[{"type":"mrkdwn","text":note}]}));
        let text = message["text"].as_str().unwrap_or(note);
        self.api_call(
            "chat.update",
            json!({"channel":conversation.channel,"ts":reference.id,"text":text,"blocks":blocks}),
            true,
        )
        .await
        .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_markdown_maps_to_mrkdwn() {
        assert_eq!(
            mrkdwn("**Shipped** [tuika#197](https://github.com/x/y/pull/197) `a<b` & co"),
            "*Shipped* <https://github.com/x/y/pull/197|tuika#197> `a&lt;b` &amp; co"
        );
        assert_eq!(mrkdwn("[bad](http://x) **"), "[bad](http://x) ");
        assert_eq!(
            mrkdwn("<@U0B2B53JJMC> <#C1|ops> <!channel> <@lower> a<b>c"),
            "<@U0B2B53JJMC> <#C1|ops> &lt;!channel&gt; &lt;@lower&gt; a&lt;b&gt;c"
        );
    }
}
