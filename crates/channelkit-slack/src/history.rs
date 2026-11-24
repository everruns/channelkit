//! Native history context for host-owned admission/backfill policy.
use super::*;

/// A normalized message paired with safe provider context for host policy.
pub struct SlackHistoryMessage {
    pub message: Message,
    pub context: SlackEventContext,
}

/// One bounded native page. The host owns its traversal and history window.
pub struct SlackHistoryPage {
    pub messages: Vec<SlackHistoryMessage>,
    pub next_cursor: Option<String>,
    pub complete: bool,
}

impl Slack {
    /// Read one bounded page without losing native subtypes, files or unfurls.
    /// Private download URLs are omitted exactly as they are in signed ingress.
    pub async fn history_with_context(
        &self,
        target: &ConversationKey,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<SlackHistoryPage> {
        self.check_scope(target)?;
        if limit == 0 || limit > 100 {
            return Err(Error::InvalidInput("history limit"));
        }
        let method = if target.thread.is_some() {
            "conversations.replies"
        } else {
            "conversations.history"
        };
        // Slack rejects JSON null for optional cursor/ts arguments.
        let mut payload = json!({"channel":target.channel,"limit":limit});
        if let Some(thread) = &target.thread {
            payload["ts"] = json!(thread);
        }
        if let Some(cursor) = cursor {
            payload["cursor"] = json!(cursor);
        }
        let response = self.api_call(method, payload, false).await?;
        let mut messages = Vec::new();
        for value in response["messages"].as_array().into_iter().flatten() {
            let mut value = value.clone();
            let context = crate::ingress::message_context(&value)?;
            // Retention tombstones and other actorless native system entries
            // cannot become messages. Do not invent an author or lose the page.
            if context.subtype.is_some() && value["user"].is_null() && value["bot_id"].is_null() {
                continue;
            }
            let object = value.as_object_mut().ok_or(Error::InvalidResponse)?;
            object.insert("channel".into(), json!(target.channel));
            object.insert("subtype".into(), Value::Null);
            if value["user"].is_null() {
                value["user"] = value["bot_id"].clone();
            }
            if let Some(message) = self.parse_message(&value, false)? {
                messages.push(SlackHistoryMessage { message, context });
            }
        }
        let next_cursor = response["response_metadata"]["next_cursor"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(str::to_owned);
        Ok(SlackHistoryPage {
            messages,
            complete: next_cursor.is_none(),
            next_cursor,
        })
    }
}
