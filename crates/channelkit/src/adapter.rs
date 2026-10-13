use crate::*;
use async_trait::async_trait;
use futures_util::stream::BoxStream;
use tokio_util::sync::CancellationToken;

pub type TextStream = BoxStream<'static, Result<String>>;
#[async_trait]
pub trait Adapter: Send + Sync {
    fn provider(&self) -> Provider;
    fn installation(&self) -> &str;
    fn capabilities(&self) -> Capabilities;
    fn receive(&self, request: &WebhookRequest) -> Result<Ingress>;
    async fn post(&self, target: &ConversationKey, content: Content) -> Result<Receipt>;
    async fn reply(&self, source: &Message, content: Content) -> Result<Receipt> {
        self.post(&source.reference.conversation, content).await
    }
    async fn react(&self, target: &MessageRef, emoji: Option<&str>) -> Result<()>;
    async fn edit(&self, _target: &MessageRef, _content: Content) -> Result<()> {
        Err(Error::Unsupported("edit"))
    }
    async fn delete(&self, _target: &MessageRef) -> Result<()> {
        Err(Error::Unsupported("delete"))
    }
    async fn history(
        &self,
        _target: &ConversationKey,
        _cursor: Option<&str>,
        _limit: usize,
    ) -> Result<HistoryPage> {
        Err(Error::Unsupported("native history"))
    }
    async fn typing(&self, _target: &MessageRef) -> Result<()> {
        Err(Error::Unsupported("typing"))
    }
    async fn stream(
        &self,
        target: &ConversationKey,
        stream: TextStream,
        cancel: CancellationToken,
    ) -> Result<Receipt> {
        self.post(target, buffer_stream(stream, cancel).await?)
            .await
    }
    /// Preserve provider reply context, including WhatsApp's reply window.
    async fn stream_reply(
        &self,
        source: &Message,
        stream: TextStream,
        cancel: CancellationToken,
    ) -> Result<Receipt> {
        self.reply(source, buffer_stream(stream, cancel).await?)
            .await
    }
    fn check_scope(&self, target: &ConversationKey) -> Result<()> {
        target.validate()?;
        if target.provider != self.provider() || target.installation != self.installation() {
            Err(Error::Scope)
        } else {
            Ok(())
        }
    }
}
async fn buffer_stream(mut stream: TextStream, cancel: CancellationToken) -> Result<Content> {
    use futures_util::StreamExt;
    let mut output = String::new();
    loop {
        tokio::select! {
            biased; _ = cancel.cancelled() => return Err(Error::Cancelled),
            next = stream.next() => match next {
                Some(chunk) => { let chunk = chunk?; if output.len().saturating_add(chunk.len()) > MAX_OUTPUT_BYTES { return Err(Error::Capacity("stream buffer")); } output.push_str(&chunk); },
                None => break,
            }
        }
    }
    Ok(Content::Text(output))
}
