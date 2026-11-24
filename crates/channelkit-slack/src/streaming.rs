//! Incremental native streams for hosts that already own event delivery and recovery.
//! No task or destructor performs I/O: the host explicitly closes every opened stream.

use super::Slack;
use channelkit::{Adapter, ConversationKey, Error, MessageRef, Result, split_text};
use serde_json::json;

/// Optional recipient context for a native Slack agent stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamRecipient {
    pub user_id: String,
    pub team_id: Option<String>,
}

impl Slack {
    /// Open a native DM-thread stream and return its checkpointable message reference.
    ///
    /// No fallback, retry, worker, or automatic cleanup is started. The host owns
    /// stream lifetime, cumulative bounds, authorization, and restart recovery.
    /// An unknown start outcome must be reconciled before opening another stream.
    pub async fn start_stream(
        &self,
        target: &ConversationKey,
        recipient: Option<&StreamRecipient>,
    ) -> Result<MessageRef> {
        self.check_stream_target(target)?;
        let mut payload = json!({"channel":target.channel,"thread_ts":target.thread});
        if let Some(recipient) = recipient {
            validate_identifier(&recipient.user_id)?;
            payload["recipient_user_id"] = json!(recipient.user_id);
            if let Some(team) = &recipient.team_id {
                validate_identifier(team)?;
                payload["recipient_team_id"] = json!(team);
            }
        }
        let response = self.api_call("chat.startStream", payload, true).await?;
        let id = response["ts"]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 256)
            .ok_or(Error::DeliveryUnknown)?;
        Ok(MessageRef {
            conversation: target.clone(),
            id: id.into(),
        })
    }

    /// Append Markdown, splitting at Slack's 12,000-character limit without truncation.
    ///
    /// Empty text is a no-op. Input is bounded by `MAX_OUTPUT_BYTES` per call.
    /// A definite refusal before the first chunk preserves its typed cause;
    /// partial or unknown acceptance retains the open reference as `PartialDelivery`.
    /// The host must not replay the full append after partial or unknown acceptance.
    pub async fn append_stream(&self, stream: &MessageRef, text: &str) -> Result<()> {
        self.check_stream_reference(stream)?;
        for (index, part) in split_text(text, 12000)?.into_iter().enumerate() {
            if let Err(source) = self.api_call(
                "chat.appendStream",
                json!({"channel":stream.conversation.channel,"ts":stream.id,"markdown_text":part}),
                true,
            )
            .await {
                if index == 0 && matches!(&source, Error::RateLimited { .. } | Error::Rejected { .. }) {
                    return Err(source);
                }
                return Err(Error::PartialDelivery {
                    confirmed: vec![stream.clone()],
                    source: Box::new(source),
                });
            }
        }
        Ok(())
    }

    /// Close an open stream. To retract it, close successfully, then call `edit`.
    ///
    /// This performs one bounded request, with no retry. Failure leaves the
    /// host-owned reference intact; an ambiguous stop is `DeliveryUnknown`.
    pub async fn stop_stream(&self, stream: &MessageRef) -> Result<()> {
        self.check_stream_reference(stream)?;
        match self
            .api_call(
                "chat.stopStream",
                json!({"channel":stream.conversation.channel,"ts":stream.id}),
                true,
            )
            .await
        {
            // A host may recover after Slack closed the known stream but before
            // its local checkpoint committed. Already closed/removed is settled.
            Err(Error::Rejected { code })
                if matches!(
                    code.as_str(),
                    "message_not_in_streaming_state" | "message_not_found"
                ) =>
            {
                Ok(())
            }
            result => result.map(|_| ()),
        }
    }

    fn check_stream_target(&self, target: &ConversationKey) -> Result<()> {
        self.check_scope(target)?;
        if !target.channel.starts_with('D') || target.thread.is_none() {
            return Err(Error::Unsupported("native Slack stream target"));
        }
        Ok(())
    }

    fn check_stream_reference(&self, stream: &MessageRef) -> Result<()> {
        self.check_stream_target(&stream.conversation)?;
        validate_identifier(&stream.id)
    }
}

fn validate_identifier(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 256 {
        return Err(Error::InvalidInput("Slack stream identifier"));
    }
    Ok(())
}
