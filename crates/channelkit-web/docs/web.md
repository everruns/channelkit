# Web conversations and SSE

Web uses the application's authenticated user/session and browser connection. It
ships no server, authentication service, database, or hidden connection worker.

```rust
use channelkit::{async_trait, Result, WebhookRequest};
use channelkit_web::{Authenticator, WebIdentity, Sink, Output, Web};
use std::sync::Arc;
struct Host;
impl Authenticator for Host {
    fn authenticate(&self, request: &WebhookRequest) -> Result<WebIdentity> {
        // Replace this example with session verification AND conversation authorization.
        // There is deliberately no permissive default authenticator.
        let _ = request;
        Err(channelkit::Error::Authentication)
    }
}
struct Browser;
#[async_trait]
impl Sink for Browser {
    async fn emit(&self, output: Output) -> Result<()> {
        // Route using output.message.conversation.channel (user) AND thread (conversation).
        // Write Protocol::AiSdk.encode(&output) or Protocol::AgUi.encode(&output)
        // to that authorized connection with backpressure.
        let _ = output;
        Ok(())
    }
}
let web = Web::new("app", Arc::new(Host), Arc::new(Browser))?;
# Ok::<(), channelkit::Error>(())
```

## Authenticated input

Implement Authenticator using the host's verified session and conversation ownership
checks. It must return a stable user ID and exact authorized conversation ID. The
adapter compares that conversation with body `id` (AI SDK) or `threadId` (AG-UI).
Never trust client `userId`, a browser-held server secret, an assistant role, or a
client-supplied tool result as authentication. Apply your host's CSRF/origin controls
and request quotas in addition to the adapter's body bounds.

AI SDK input reads the final user message's text parts; AG-UI input reads the final
user message's text content. Message IDs are required for semantic deduplication.
Non-text parts and assistant/tool roles are rejected; earlier client history is not
promoted into agent context. Load authoritative conversation history in the host.

Explicit action input has `type: action`, `eventId`, `actionId`, `messageId`, optional
`value`, and the conversation `id`. Actor identity always comes from Authenticator.
The host binds the action and source message to pending work, checks the expected
actor and expiry, then continues its own execution. An action event is not approval.

Keys use channel = authenticated user ID and thread = authorized conversation ID.
Preserve both when routing output; a conversation string alone is not a user boundary.
Parsing produces an Ingress but starts no handler or stream. The host accepts work,
opens the response and explicitly dispatches the event.

## Streaming output

Implement Sink to route Output messages to a host-owned connection or transport.
It must check destination ownership, serialize writes, enforce backpressure, and
return delivery failures. No in-memory replay/history guarantee is implied. Use
separate host persistence or a durable execution system for reconnection/recovery.
Outbound message IDs use fresh cryptographic randomness across process restarts.

`Protocol::AiSdk.encode` emits UI message stream SSE including start/text-start,
text-delta, text-end/finish, and sanitized error frames. Set
`Content-Type: text/event-stream` and `x-vercel-ai-ui-message-stream: v1` in the host;
send `data: [DONE]\n\n` when that response completes. `Protocol::AgUi.encode`
emits text-message start/content/end and run errors; the host supplies RUN_STARTED
and RUN_FINISHED around its complete run, which may include multiple messages or
tool calls. These encoders do not claim full AG-UI agent/tool-state execution.

Streaming uses shared limits of 512 KiB, 4,096 chunks and five minutes. Cancellation,
source failure, sink failure and capacity errors stop the stream. After an accepted
start, failures retain its MessageRef in PartialDelivery and attempt a sanitized
error frame; the host must close its connection on completion or error. Failure on
the first emission is DeliveryUnknown. Never replay a partially delivered stream
without host reconciliation. Static posts use the same streaming path.

Text/Markdown and static cards are supported. Interactive output cards, reactions,
edit/delete, native history, typing, attachments, and multi-part input are explicitly
unsupported in this version. Explicit incoming action events can still be emitted by
a host-owned UI; the adapter does not fabricate provider-specific card rendering.

## Verification

`cargo test -p channelkit-web` exercises session rejection, conversation isolation,
role/part validation, authenticated actions, coordinator dispatch to a sink, SSE frames,
multiple unique message IDs, cancellation, size limits and partial failures.
A deployed host still needs browser/authentication, reconnect and connection-lifecycle
E2E proof. Local sink tests do not establish the consuming application's security.

Sources: [Chat SDK Web semantics](https://chat-sdk.dev/adapters/official/web),
[AI SDK stream protocol](https://ai-sdk.dev/docs/ai-sdk-ui/stream-protocol), and
[AG-UI events](https://docs.ag-ui.com/concepts/events).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.1/channelkit/guide/).
