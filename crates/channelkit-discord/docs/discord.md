# Discord interactions and Gateway input

Discord HTTP interactions and Gateway events have different trust and lifecycle
contracts. This crate exposes both without starting a WebSocket client or HTTP server.

## Handle a signed command

```rust,no_run
use channelkit::{Adapter, Content};
use channelkit_discord::Discord;

pub async fn example(
    request: &channelkit::WebhookRequest,
    key_hex: &str,
) -> channelkit::Result<()> {
    let discord = Discord::new(
        "guild-install",
        "application-id",
        "guild-id",
        "bot-user-id",
        "host-resolved-bot-token",
        key_hex,
    )?;
    let ingress = discord.receive(request)?;
    // Persist/accept events before returning ingress.response within Discord's deadline.
    for event in ingress.events {
        if let channelkit::EventKind::Message(message) = event.kind {
            discord
                .reply(&message, Content::Text("Command completed.".into()))
                .await?;
        }
    }
    Ok(())
}
```

### Configure the application

Constructor application, guild and bot IDs must be Discord's numeric snowflakes;
placeholders above illustrate configuration names. The public key is 32-byte Ed25519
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
