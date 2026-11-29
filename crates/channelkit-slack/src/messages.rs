//! Slack-native message options. Approval authorization and persistence stay in the host.
use super::{Slack, render};
use channelkit::{
    Adapter, Content, ConversationKey, DeliveryStatus, Error, MessageRef, Receipt, ReceiptObserver,
    Result, split_markdown, split_markdown_bounded, split_text, split_text_bounded,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

/// Slack permits fifty 12,000-character Markdown blocks in one message.
pub const MAX_MARKDOWN_CHARS: usize = 600_000;
const MAX_MARKDOWN_BYTES: usize = MAX_MARKDOWN_CHARS * 4;

/// Render large Markdown as bounded groups with a notification fallback.
/// The host authorizes mentions and chooses its cumulative output budget.
pub fn markdown_payloads(text: &str) -> Result<Vec<Value>> {
    if text.is_empty()
        || text.len() > MAX_MARKDOWN_BYTES
        || text.chars().count() > MAX_MARKDOWN_CHARS
    {
        return Err(Error::InvalidInput("Slack Markdown bounds"));
    }
    let fallback = text.chars().take(3000).collect::<String>();
    let parts = match split_markdown_bounded(text, 12000, MAX_MARKDOWN_BYTES) {
        Ok(parts) => parts,
        // Unrepresentable fence headers can safely be sent as literal text before
        // any provider write. This preserves content and the splitter's work bounds.
        Err(Error::InvalidInput("markdown fence bounds")) => {
            return Ok(split_text_bounded(text, 40000, MAX_MARKDOWN_BYTES)?
                .into_iter()
                .map(|text| json!({"text":text,"mrkdwn":false}))
                .collect());
        }
        Err(error) => return Err(error),
    };
    Ok(parts.chunks(50).map(|parts| json!({"text":fallback,"blocks":parts.iter().map(|part| json!({"type":"markdown","text":part})).collect::<Vec<_>>()})).collect())
}

#[derive(Clone, Debug, Default)]
pub struct SlackPostOptions {
    pub metadata: Option<SlackMessageMetadata>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SlackMessageMetadata {
    pub event_type: String,
    pub event_payload: BTreeMap<String, Value>,
}

/// Independent IDs and values let hosts bind native actions to their own pending work.
#[derive(Clone, Debug)]
pub struct SlackButton {
    pub action_id: String,
    pub label: String,
    pub value: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SlackCard {
    pub title: Option<String>,
    pub text: String,
    pub actions: Vec<SlackButton>,
}

/// A credential-bearing response handle. Serialize only into encrypted host storage.
/// Never put it in agent input, logs, events, or untrusted client state.
#[derive(Clone, Serialize, Deserialize)]
pub struct SlackResponseUrl {
    installation: String,
    team: String,
    url: String,
    expires_at: u64,
}
impl std::fmt::Debug for SlackResponseUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SlackResponseUrl([REDACTED])")
    }
}

impl SlackCard {
    fn render(&self) -> Result<Value> {
        if self.text.is_empty()
            || self.text.chars().count() > 3000
            || self.actions.len() > 5
            || self
                .title
                .as_ref()
                .is_some_and(|title| title.is_empty() || title.chars().count() > 150)
        {
            return Err(Error::InvalidInput("Slack card bounds"));
        }
        let mut blocks = vec![];
        if let Some(title) = &self.title {
            blocks.push(json!({"type":"header","text":{"type":"plain_text","text":title}}));
        }
        blocks.push(json!({"type":"section","text":{"type":"plain_text","text":self.text}}));
        let mut elements = vec![];
        let mut seen = std::collections::HashSet::new();
        for action in &self.actions {
            if action.action_id.is_empty()
                || action.action_id.len() > 255
                || !seen.insert(&action.action_id)
                || action.label.is_empty()
                || action.label.chars().count() > 75
                || action
                    .value
                    .as_ref()
                    .is_some_and(|value| value.len() > 2000)
            {
                return Err(Error::InvalidInput("Slack card action"));
            }
            let mut element = json!({"type":"button","action_id":action.action_id,"text":{"type":"plain_text","text":action.label}});
            if let Some(value) = &action.value {
                element["value"] = json!(value);
            }
            if let Some(link) = &action.url {
                let url =
                    url::Url::parse(link).map_err(|_| Error::InvalidInput("Slack button URL"))?;
                if link.len() > 3000
                    || url.scheme() != "https"
                    || url.host_str().is_none()
                    || !url.username().is_empty()
                    || url.password().is_some()
                {
                    return Err(Error::InvalidInput("Slack button URL"));
                }
                element["url"] = json!(link);
            }
            elements.push(element);
        }
        if !elements.is_empty() {
            blocks.push(json!({"type":"actions","elements":elements}));
        }
        let text = match &self.title {
            Some(title) => format!("{title}\n{}", self.text),
            None => self.text.clone(),
        };
        Ok(json!({"text":text,"blocks":blocks}))
    }
}

impl SlackPostOptions {
    fn validate(&self) -> Result<()> {
        if let Some(metadata) = &self.metadata
            && (metadata.event_type.is_empty()
                || metadata.event_type.len() > 256
                || serde_json::to_vec(metadata)
                    .map_err(|_| Error::InvalidInput("Slack metadata"))?
                    .len()
                    > 3000)
        {
            return Err(Error::InvalidInput("Slack metadata bounds"));
        }
        Ok(())
    }
}

impl Slack {
    pub(super) async fn edit_content(&self, target: &MessageRef, content: Content) -> Result<()> {
        self.check_scope(&target.conversation)?;
        content.validate()?;
        let mut payload = match &content {
            Content::Markdown(text) => {
                let mut parts = markdown_payloads(text)?;
                if parts.len() != 1 {
                    return Err(Error::Capacity("Slack replacement requires one message"));
                }
                parts.remove(0)
            }
            Content::Text(text) => {
                if text.chars().count() > 40_000 {
                    return Err(Error::InvalidInput("Slack replacement text bounds"));
                }
                // Retraction must remove previously rendered blocks explicitly.
                json!({"text":text,"mrkdwn":false,"blocks":[]})
            }
            _ => render(&content)?,
        };
        if payload.get("blocks").is_none() {
            payload["blocks"] = json!([]);
        }
        payload["channel"] = json!(target.conversation.channel);
        payload["ts"] = json!(target.id);
        payload["unfurl_links"] = json!(false);
        payload["unfurl_media"] = json!(false);
        match self.api_call("chat.update", payload.clone(), false).await {
            Err(Error::Rejected { code }) if code == "invalid_blocks" => {
                // A definite Markdown rejection permits one full, in-place plain
                // replacement. Never truncate or discard a card's actions.
                if let Content::Markdown(text) = &content
                    && text.chars().count() <= 40_000
                {
                    payload["text"] = json!(text);
                    payload["blocks"] = json!([]);
                    payload["mrkdwn"] = json!(false);
                    self.api_call("chat.update", payload, false).await?;
                    Ok(())
                } else {
                    Err(Error::Rejected { code })
                }
            }
            result => result.map(|_| ()),
        }
    }

    /// Post with host-owned correlation metadata, preserving every split-message receipt.
    pub async fn post_with_options(
        &self,
        target: &ConversationKey,
        content: Content,
        options: &SlackPostOptions,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        options.validate()?;
        content.validate()?;
        if let Content::Ui(ui) = &content {
            return self.post_ui(target, ui, options, None).await;
        }
        let contents = match &content {
            Content::Card(_) => vec![content],
            _ => {
                let markdown = matches!(content, Content::Markdown(_));
                let parts = if markdown {
                    split_markdown(content.text(), 12000)?
                } else {
                    split_text(content.text(), 4000)?
                };
                parts
                    .into_iter()
                    .map(|part| {
                        if markdown {
                            Content::Markdown(part)
                        } else {
                            Content::Text(part)
                        }
                    })
                    .collect()
            }
        };
        let payloads = contents.iter().map(render).collect::<Result<Vec<_>>>()?;
        self.post_payloads(target, payloads, options, None).await
    }

    /// Preserve each accepted part through a host callback, with no implicit retry.
    pub async fn post_observed(
        &self,
        target: &ConversationKey,
        content: Content,
        options: &SlackPostOptions,
        observer: &dyn ReceiptObserver,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        options.validate()?;
        content.validate()?;
        if let Content::Ui(ui) = &content {
            return self.post_ui(target, ui, options, Some(observer)).await;
        }
        let payloads = match &content {
            Content::Markdown(text) => split_markdown(text, 12000)?
                .into_iter()
                .map(|part| render(&Content::Markdown(part)))
                .collect::<Result<Vec<_>>>()?,
            Content::Text(text) => split_text(text, 4000)?
                .into_iter()
                .map(|part| render(&Content::Text(part)))
                .collect::<Result<Vec<_>>>()?,
            _ => vec![render(&content)?],
        };
        self.post_payloads(target, payloads, options, Some(observer))
            .await
    }

    /// Slack-native grouped Markdown; bounded independently of coordinator output.
    pub async fn post_markdown(
        &self,
        target: &ConversationKey,
        text: &str,
        options: &SlackPostOptions,
        observer: Option<&dyn ReceiptObserver>,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        options.validate()?;
        self.post_payloads(target, markdown_payloads(text)?, options, observer)
            .await
    }

    /// Post exactly one Markdown message, retaining a host's optional stable ID.
    /// A definite formatting refusal permits one full plain replacement only
    /// when it also fits one message; no fallback silently splits or truncates.
    pub async fn post_markdown_single(
        &self,
        target: &ConversationKey,
        text: &str,
        options: &SlackPostOptions,
        client_message_id: Option<&str>,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        options.validate()?;
        if client_message_id.is_some_and(|id| {
            id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        }) {
            return Err(Error::InvalidInput("Slack client message identifier"));
        }
        let payloads = markdown_payloads(text)?;
        if payloads.len() != 1 {
            return Err(Error::Capacity("Slack single message"));
        }
        self.post_payloads_policy(target, payloads, options, None, true, client_message_id)
            .await
    }

    pub async fn post_card(
        &self,
        target: &ConversationKey,
        card: &SlackCard,
        options: &SlackPostOptions,
    ) -> Result<Receipt> {
        self.check_scope(target)?;
        options.validate()?;
        self.post_payloads(target, vec![card.render()?], options, None)
            .await
    }

    pub(crate) async fn post_payloads(
        &self,
        target: &ConversationKey,
        payloads: Vec<Value>,
        options: &SlackPostOptions,
        observer: Option<&dyn ReceiptObserver>,
    ) -> Result<Receipt> {
        self.post_payloads_policy(target, payloads, options, observer, false, None)
            .await
    }

    async fn post_payloads_policy(
        &self,
        target: &ConversationKey,
        payloads: Vec<Value>,
        options: &SlackPostOptions,
        observer: Option<&dyn ReceiptObserver>,
        single_message: bool,
        client_message_id: Option<&str>,
    ) -> Result<Receipt> {
        let mut messages = vec![];
        let mut pending = payloads
            .into_iter()
            .map(|payload| (payload, true))
            .collect::<VecDeque<_>>();
        while let Some((mut payload, allow_fallback)) = pending.pop_front() {
            set_destination(&mut payload, target);
            if let Some(id) = client_message_id {
                payload["client_msg_id"] = json!(id);
            }
            if let Some(metadata) = &options.metadata {
                payload["metadata"] = json!(metadata);
            }
            let result = match self
                .api_call("chat.postMessage", payload.clone(), true)
                .await
            {
                Err(Error::Rejected { code }) if code == "invalid_blocks" && allow_fallback => {
                    // A definite formatting refusal permits one plain-text alternative.
                    // Cards must never lose actions, and unknown acceptance never falls back.
                    if let Some(fallbacks) = markdown_fallback(payload) {
                        if single_message && fallbacks.len() != 1 {
                            return Err(Error::Rejected { code });
                        }
                        for fallback in fallbacks.into_iter().rev() {
                            pending.push_front((fallback, false));
                        }
                        continue;
                    } else {
                        Err(Error::Rejected { code })
                    }
                }
                result => result,
            };
            let result = result.and_then(|response| {
                response["ts"]
                    .as_str()
                    .filter(|ts| !ts.is_empty())
                    .map(str::to_owned)
                    .ok_or(Error::DeliveryUnknown)
            });
            let id = match result {
                Ok(id) => id,
                Err(source) if !messages.is_empty() => {
                    return Err(Error::PartialDelivery {
                        confirmed: messages,
                        source: Box::new(source),
                    });
                }
                Err(error) => return Err(error),
            };
            messages.push(MessageRef {
                conversation: target.clone(),
                id,
            });
            if let Some(observer) = observer
                && let Err(source) = observer
                    .confirmed(messages.last().ok_or(Error::InvalidResponse)?)
                    .await
            {
                return Err(Error::PartialDelivery {
                    confirmed: messages,
                    source: Box::new(source),
                });
            }
        }
        Ok(Receipt {
            messages,
            status: DeliveryStatus::Accepted,
        })
    }

    /// Post a private card to a verified requester in this conversation.
    /// The host, not Slack transport authentication, authorizes the named user.
    pub async fn post_ephemeral(
        &self,
        target: &ConversationKey,
        user: &str,
        card: &SlackCard,
    ) -> Result<String> {
        self.check_scope(target)?;
        if user.is_empty() || user.len() > 256 {
            return Err(Error::InvalidInput("Slack ephemeral recipient"));
        }
        let mut payload = card.render()?;
        set_destination(&mut payload, target);
        payload["user"] = json!(user);
        let result = self.api_call("chat.postEphemeral", payload, true).await?;
        result["message_ts"]
            .as_str()
            .filter(|ts| !ts.is_empty())
            .map(str::to_owned)
            .ok_or(Error::DeliveryUnknown)
    }

    pub async fn edit_card(&self, target: &MessageRef, card: &SlackCard) -> Result<()> {
        self.check_scope(&target.conversation)?;
        if target.id.is_empty() || target.id.len() > 256 {
            return Err(Error::InvalidInput("Slack message reference"));
        }
        let mut payload = card.render()?;
        payload["channel"] = json!(target.conversation.channel);
        payload["ts"] = json!(target.id);
        self.api_call("chat.update", payload, true).await?;
        Ok(())
    }

    /// Replace a private card through its verified, expiring interaction response URL.
    /// Bot credentials are never sent to this endpoint. The host enforces Slack's
    /// response-use limit and requester/pending-action authorization.
    pub async fn replace_ephemeral(
        &self,
        response: &SlackResponseUrl,
        card: &SlackCard,
    ) -> Result<()> {
        self.token()?;
        if response.installation != self.installation || response.team != self.team {
            return Err(Error::Scope);
        }
        if self.clock.now() >= response.expires_at {
            return Err(Error::ReplyWindowClosed);
        }
        validate_response_url(&response.url, &self.team)?;
        let mut payload = card.render()?;
        payload["replace_original"] = json!(true);
        payload["response_type"] = json!("ephemeral");
        let result = self
            .transport
            .execute(channelkit::http::Request {
                method: "POST".into(),
                url: response.url.clone(),
                headers: BTreeMap::from([("content-type".into(), "application/json".into())]),
                body: payload.to_string().into_bytes(),
                max_response_bytes: 64 * 1024,
            })
            .await
            .map_err(|error| match error {
                Error::Transport | Error::Capacity(_) | Error::InvalidResponse => {
                    Error::DeliveryUnknown
                }
                other => other,
            })?;
        if let Some(error) = result.rate_limit() {
            return Err(error);
        }
        if result.status >= 500 {
            return Err(Error::DeliveryUnknown);
        }
        if result.status / 100 != 2 {
            return Err(Error::Rejected {
                code: format!("interaction_http_{}", result.status),
            });
        }
        Ok(())
    }

    pub(super) fn interaction_response(&self, value: &Value) -> Result<Option<SlackResponseUrl>> {
        if value["type"] != "block_actions" || value["container"]["is_ephemeral"] != true {
            return Ok(None);
        }
        let Some(url) = value["response_url"].as_str() else {
            return Ok(None);
        };
        validate_response_url(url, &self.team)?;
        Ok(Some(SlackResponseUrl {
            installation: self.installation.clone(),
            team: self.team.clone(),
            url: url.into(),
            expires_at: self.clock.now().saturating_add(1800),
        }))
    }
}

fn set_destination(payload: &mut Value, target: &ConversationKey) {
    payload["channel"] = json!(target.channel);
    if let Some(thread) = &target.thread {
        payload["thread_ts"] = json!(thread);
    }
    payload["unfurl_links"] = json!(false);
    payload["unfurl_media"] = json!(false);
}

fn markdown_fallback(mut payload: Value) -> Option<Vec<Value>> {
    let blocks = payload["blocks"].as_array()?;
    if blocks.is_empty() || !blocks.iter().all(|block| block["type"] == "markdown") {
        return None;
    }
    let text = blocks
        .iter()
        .map(|block| block["text"].as_str())
        .collect::<Option<Vec<_>>>()?
        .join("\n");
    payload.as_object_mut()?.remove("blocks");
    payload["mrkdwn"] = json!(false);
    Some(
        split_text_bounded(&text, 40000, 4 * 1024 * 1024)
            .ok()?
            .into_iter()
            .map(|text| {
                let mut part = payload.clone();
                part["text"] = json!(text);
                part
            })
            .collect(),
    )
}

fn validate_response_url(value: &str, team: &str) -> Result<()> {
    let url = url::Url::parse(value).map_err(|_| Error::InvalidInput("Slack response URL"))?;
    if value.len() > 4096
        || url.scheme() != "https"
        || url.host_str() != Some("hooks.slack.com")
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.path().starts_with("/actions/")
        || url.path_segments().and_then(|mut segments| segments.nth(1)) != Some(team)
    {
        return Err(Error::InvalidInput("Slack response URL"));
    }
    Ok(())
}
