# Discord interactions and Gateway input

Discord HTTP interactions and Gateway events have different trust and lifecycle
contracts. This crate exposes both without starting a WebSocket client or HTTP server.

## Handle a signed command

Reuse the configured `Discord` adapter so a worker can find the interaction token.
In your HTTP route, call `verify`, accept and deduplicate the events, then return
`ingress.response` within Discord’s deadline. Only after the deferred response
has been sent should a worker call `complete` for an authorized command.

```rust,no_run
use channelkit::{Adapter, Content, Ingress, Message, Receipt, Result, WebhookRequest};
use channelkit_discord::Discord;

pub fn verify(bot: &Discord, request: &WebhookRequest) -> Result<Ingress> {
    bot.receive(request)
}

pub async fn complete(bot: &Discord, command: &Message) -> Result<Receipt> {
    bot.reply(command, Content::Text("Command completed.".into())).await
}
```

### Configure the application

Pass your installation name, numeric application, guild and bot IDs, bot token and
public key to `Discord::new`. The public key is a 32-byte Ed25519 key
encoded as hex, taken from the Developer Portal. Add your interaction endpoint, install
the app in the designated guild, register application commands, and grant the bot
permissions for the channel operations used. Ordinary message content and reaction
input also need the relevant Gateway intents and any platform approval.

## Signed HTTP interactions

`receive` verifies `X-Signature-Ed25519` over timestamp + original body bytes, checks a
five-minute clock window, and pins application/guild identity. Ping returns Pong.
Application commands normalize to mentioned Messages; command options remain JSON
text, never shell arguments. Buttons/selects normalize to Actions retaining the
source message ID; feedback still requires host correlation and authorization.
DM interactions, autocomplete and modal submissions are outside this initial slice.

### Acknowledge each interaction

| Input | Suggested response | Next step |
| --- | --- | --- |
| Ping | Pong | Return the verification response. |
| Command | Deferred response (type 5) | Use `reply` on the saved message to complete the original response. |
| Button or select | Deferred update (type 6) | Edit the original card or post a separate reply. |

A new channel post leaves a deferred command unresolved. Your host must accept
the work and return the response within Discord's deadline.

The default InteractionStore retains up to
1,024 private tokens with a conservative 14-minute lifetime. Tokens are not serialized
into Message/Event/Receipt or exposed by Debug. A host can implement InteractionStore
for encrypted restart retention. Expired or missing context fails with
`ReplyWindowClosed`; it never falls back to an unrelated channel post.
> **Keep tokens private.** Encrypt interaction context if it must survive a restart.

## Host-owned Gateway

Pass dispatches from an authenticated Discord Gateway connection to
`receive_gateway_dispatch(session_id, sequence, event_name, data)`. This is a trusted
host entry point, not an unsigned webhook verifier. Never expose it directly to public
JSON input. The host owns identify/resume, intents, heartbeats, reconnects, sequencing,
and durable delivery; the crate launches no Gateway task. Scope and bot filtering are
still enforced. Message create/update/delete and reaction add/remove are normalized.
Hydrate partial message updates missing author/content before calling it. Session and
sequence form semantic event identity; Gateway input still needs host deduplication.

## REST output and limits

Use the native channel ID as `ConversationKey.channel`, including for native Discord
threads; `thread` must be absent. Before normal REST operations, the adapter fetches
the channel and checks the configured guild. Interaction replies use the authenticated
stored channel context. All posts disable automatic mention parsing.

### Message limits

Text is bounded to 2,000 characters. Cards use an embed and up to five buttons, with
native title/body/custom-ID/label bounds. Static cards and Markdown are supported;
file upload/download is not. Edit/delete, native history, typing and reactions are
implemented. Add a Unicode emoji or `name:emoji_id` reaction; remove it explicitly
with `remove_reaction`. `react(None)` cannot identify which reaction to remove.

### History and streaming

History uses native `before` cursors. Streaming buffers bounded text before posting.
A host-owned TokenProvider can replace static bot credentials. HTTP failures retain
unknown acceptance and are never blindly retried.

## Verification

```sh
cargo test -p channelkit-discord
```

The local suite signs fixtures with newly generated Ed25519 keys,
checks tampering, scope, expiry/capacity, Gateway normalization and actual loopback
REST operations. No Discord-origin message, interaction acknowledgement deadline,
Gateway reconnect or live account permission proof is claimed by these local tests.

## References

[Chat SDK Discord semantics](https://chat-sdk.dev/adapters/official/discord),
[Discord interactions](https://docs.discord.com/developers/interactions/receiving-and-responding),
and [Discord Gateway](https://docs.discord.com/developers/events/gateway).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).

## Generated UI in the source tree

Rich UI uses an embed and up to five rows of buttons or select menus. Message forms, button confirmations and independent button values fail before sending. Edits clear stale embeds and controls.

## Hosted charts and images

Each `UiBlock::Image` becomes an embed with the HTTPS image URL and a visible
title from its alternative text. Use a trusted host URL. Discord may proxy
the image. The adapter checks the ten-embed limit, combined character budget,
2,048-byte URL limit and 256-character title limit. Other text consumes one
embed. A raw chart block uses its compact summary.
