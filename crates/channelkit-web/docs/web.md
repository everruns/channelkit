# Web conversations and SSE

Web uses the application's authenticated user/session and browser connection. It
ships no server, authentication service, database, or hidden connection worker.

## Connect a session and a browser

This skeleton rejects all requests until you implement session verification. Replace the placeholder sink before serving traffic.

```rust
fn main() -> channelkit::Result<()> {
    use channelkit::{Result, WebhookRequest, async_trait};
    use channelkit_web::{Authenticator, Output, Sink, Web, WebIdentity};
    use std::sync::Arc;
    struct Host;
    impl Authenticator for Host {
        fn authenticate(
            &self,
            request: &WebhookRequest,
        ) -> Result<WebIdentity> {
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
            Err(channelkit::Error::Unsupported("browser sink not configured"))
        }
    }
    let _web = Web::new("app", Arc::new(Host), Arc::new(Browser))?;
    Ok(())
}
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

### Validate an action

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

For incremental output, call `Web::stream` through the `Adapter` trait with the
verified conversation key. A message handler’s `ctx.thread().stream` uses
`stream_reply`, which buffers by default on Web. The
[provider tour](https://github.com/everruns/channelkit/blob/main/examples/providers/src/main.rs)
shows the direct path and the host’s final frame.

### Custom UI

By default `Content::Ui` travels as Markdown fallback text. Opt in with
`Web::with_ui()` for a single `OutputKind::Ui` snapshot. The AI SDK encoder uses
`data-channelkit` and AG-UI uses a `CUSTOM` event named `channelkit.ui`.
The host owns the outer stream lifecycle. `Web::update_ui` emits another snapshot
with the same message ID. Serialize updates and validate actions against the
saved message and actor. The [browser example](https://github.com/everruns/channelkit/blob/main/docs/ui.md)
renders those blocks locally.

### Choose the wire protocol

| Encoder | Adapter output | Host responsibility |
| --- | --- | --- |
| `Protocol::AiSdk.encode` | Start, text start/delta/end, finish and sanitized error frames | Set `Content-Type: text/event-stream` and `x-vercel-ai-ui-message-stream: v1`. End with `data: [DONE]\n\n`. |
| `Protocol::AgUi.encode` | Text message start/content/end and run errors | Send `RUN_STARTED` and `RUN_FINISHED` around the entire run, including any tool calls. |

The host owns AG-UI agent and tool state across messages.

### Handle a broken stream

Streaming uses shared limits of 512 KiB, 4,096 chunks and five minutes. Cancellation,
source failure, sink failure and capacity errors stop the stream. After an accepted
start, failures retain its MessageRef in PartialDelivery and attempt a sanitized
error frame; the host must close its connection on completion or error. Failure on
the first emission is DeliveryUnknown. Never replay a partially delivered stream
without host reconciliation. Text posts use the same streaming path.

### Supported content

Text/Markdown and static cards are supported. Interactive output cards, reactions,
edit/delete, native history, typing, attachments, and multi-part input are explicitly
unsupported in this version. Explicit incoming action events can still be emitted by
a host-owned UI; the adapter does not fabricate provider-specific card rendering.

## Verification

```sh
cargo test -p channelkit-web
```

The local suite exercises session rejection, conversation isolation,
role/part validation, authenticated actions, coordinator dispatch to a sink, SSE frames,
multiple unique message IDs, cancellation, size limits and partial failures.
A deployed host still needs browser/authentication, reconnect and connection-lifecycle
E2E proof. Local sink tests do not establish the consuming application's security.

## References

[Chat SDK Web semantics](https://chat-sdk.dev/adapters/official/web),
[AI SDK stream protocol](https://ai-sdk.dev/docs/ai-sdk-ui/stream-protocol), and
[AG-UI events](https://docs.ag-ui.com/concepts/events).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).

## Chart data parts

Enable `with_ui()` for clients using the chart renderer. A `chart` block contains
validated series, labels and formatting. The reference `renderUi` handles it
directly. `renderChart(parent, chart)` also works independently with validated
input. Series toggles, point inspection, the recent window and the table are
local controls. Replacing a snapshot resets these controls. Use CSS variables
`--chart-1` through `--chart-8` for host colors. Legacy text sinks receive the
Unicode summary. Use `UiDocument::update_chart` followed by `Web::update_ui`
for an authorized replacement with the original message ID.

The `plot` block carries ChartSpec v1. Use `renderUi` or call
`renderPlot(parent, spec)` with server-validated input. The legend keeps stack
totals fixed when hiding series. The table exposes raw samples and both band
edges. Replace a plot with `UiPatch::Replace`. Classic charts retain their
recent-window control.
