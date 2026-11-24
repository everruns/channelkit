//! Provider context that a neutral message cannot express. Response credentials stay separate.
use super::Slack;
use channelkit::{Error, Ingress, MAX_WEBHOOK_BYTES, Result, WebhookRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Normalized events plus Slack-native context for the host's routing policy.
pub struct SlackIngress {
    pub ingress: Ingress,
    pub context: SlackEventContext,
    /// Present only for the explicitly host-authenticated Socket Mode entry point.
    /// The host decides when to acknowledge this envelope after accepting work.
    pub envelope_id: Option<String>,
    /// Private response credential, kept outside serializable context and neutral events.
    pub interaction_response: Option<super::SlackResponseUrl>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlackEventContext {
    pub channel_type: Option<String>,
    pub subtype: Option<String>,
    pub files: Vec<SlackFile>,
    pub attachments: Vec<SlackAttachment>,
    pub interaction: Option<SlackInteractionContext>,
}

/// Private download URLs are deliberately omitted. Fetch native bytes by file ID.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlackFile {
    pub id: Option<String>,
    pub name: Option<String>,
    pub mimetype: Option<String>,
    pub filetype: Option<String>,
    pub size: Option<u64>,
    pub is_external: bool,
    pub permalink: Option<String>,
}

/// Untrusted legacy attachment/unfurl display data; URLs grant no fetch permission.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlackAttachment {
    pub title: Option<String>,
    pub title_link: Option<String>,
    pub text: Option<String>,
    pub fallback: Option<String>,
    pub pretext: Option<String>,
    pub image_url: Option<String>,
    pub thumb_url: Option<String>,
    pub author_name: Option<String>,
    pub service_name: Option<String>,
    pub original_url: Option<String>,
    pub app_unfurl_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlackInteractionContext {
    pub is_ephemeral: bool,
    pub message_ts: Option<String>,
    pub thread_ts: Option<String>,
}

impl Slack {
    /// Verify the original HTTP bytes, then preserve typed provider context.
    /// Parsing does not accept durable work, authorize actors, or start handlers.
    pub fn receive_with_context(&self, request: &WebhookRequest) -> Result<SlackIngress> {
        self.verify(request)?;
        let value = if request
            .header_value("content-type")
            .is_some_and(|v| v.starts_with("application/x-www-form-urlencoded"))
        {
            let fields = url::form_urlencoded::parse(&request.body)
                .into_owned()
                .collect::<std::collections::BTreeMap<_, _>>();
            if let Some(payload) = fields.get("payload") {
                serde_json::from_str(payload)
                    .map_err(|_| Error::InvalidInput("Slack interaction JSON"))?
            } else {
                serde_json::to_value(fields)
                    .map_err(|_| Error::InvalidInput("Slack command form"))?
            }
        } else {
            serde_json::from_slice(&request.body)
                .map_err(|_| Error::InvalidInput("Slack webhook JSON"))?
        };
        self.normalize_with_context(value, None)
    }

    /// Normalize an envelope from a connection authenticated by the host's Slack app token.
    ///
    /// This is a trusted transport entry point, never an unsigned HTTP verifier.
    /// The host owns connection authentication, reconnects and ACK timing. Workspace
    /// scope and body bounds still apply; no request field enables this path in HTTP.
    pub fn receive_socket_mode(&self, bytes: &[u8]) -> Result<SlackIngress> {
        if bytes.len() > MAX_WEBHOOK_BYTES {
            return Err(Error::Capacity("Slack socket envelope"));
        }
        let envelope: Value =
            serde_json::from_slice(bytes).map_err(|_| Error::InvalidInput("Slack socket JSON"))?;
        if !matches!(
            envelope["type"].as_str(),
            Some("events_api" | "interactive" | "slash_commands")
        ) {
            return Err(Error::Unsupported("Slack socket envelope"));
        }
        let id = envelope["envelope_id"]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 256)
            .ok_or(Error::InvalidInput("Slack socket envelope identifier"))?;
        let payload = &envelope["payload"];
        // A URL challenge has no workspace binding and is only valid on signed HTTP.
        if payload["type"] == "url_verification" {
            return Err(Error::Scope);
        }
        self.normalize_with_context(payload.clone(), Some(id.into()))
    }

    fn normalize_with_context(
        &self,
        value: Value,
        envelope_id: Option<String>,
    ) -> Result<SlackIngress> {
        let ingress = self.decode(value.clone())?;
        let interaction_response = self.interaction_response(&value)?;
        let event = if value["type"] == "event_callback" {
            if value["event"]["subtype"] == "message_changed" {
                &value["event"]["message"]
            } else {
                &value["event"]
            }
        } else {
            &value
        };
        let interaction = (value["type"] == "block_actions").then(|| SlackInteractionContext {
            is_ephemeral: value["container"]["is_ephemeral"]
                .as_bool()
                .unwrap_or(false),
            message_ts: value["message"]["ts"]
                .as_str()
                .or_else(|| value["container"]["message_ts"].as_str())
                .map(str::to_owned),
            thread_ts: value["message"]["thread_ts"]
                .as_str()
                .or_else(|| value["container"]["thread_ts"].as_str())
                .map(str::to_owned),
        });
        Ok(SlackIngress {
            ingress,
            envelope_id,
            interaction_response,
            context: SlackEventContext {
                interaction,
                ..message_context(event)?
            },
        })
    }
}

pub(super) fn message_context(event: &Value) -> Result<SlackEventContext> {
    let parse_list =
        |field: &str| -> Vec<Value> { event[field].as_array().cloned().unwrap_or_default() };
    let files = parse_list("files")
        .into_iter()
        .map(serde_json::from_value)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::InvalidInput("Slack file context"))?;
    let attachments = parse_list("attachments")
        .into_iter()
        .map(serde_json::from_value)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::InvalidInput("Slack attachment context"))?;
    Ok(SlackEventContext {
        channel_type: event["channel_type"].as_str().map(str::to_owned),
        subtype: event["subtype"].as_str().map(str::to_owned),
        files,
        attachments,
        interaction: None,
    })
}

pub(super) fn has_display_attachments(event: &Value) -> bool {
    let usable = |field: &str, keys: &[&str]| {
        event[field].as_array().into_iter().flatten().any(|value| {
            keys.iter()
                .any(|key| value[*key].as_str().is_some_and(|text| !text.is_empty()))
        })
    };
    usable(
        "attachments",
        &[
            "title",
            "text",
            "fallback",
            "pretext",
            "image_url",
            "thumb_url",
        ],
    ) || usable("files", &["id", "name", "permalink"])
}
