# X public replies and private messages

Public post threads and private peer conversations have distinct structured keys.
The adapter never redirects a failed DM into a public post.

> **Source only.** Use the Channelkit checkout for this adapter. Live messaging setup remains incomplete.

## Reply to a public thread

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey, Provider};
use channelkit_x::X;

pub async fn example() -> channelkit::Result<()> {
    let x = X::new(
        "account",
        "12345",
        "host-resolved-user-access-token",
        "host-resolved-consumer-secret",
    )?;
    let thread = ConversationKey::new(
        Provider::X,
        "account",
        "public",
        Some("1234567890".into()),
    )?;
    let sent = x
        .post(&thread, Content::Text("Thanks for the question.".into()))
        .await?;
    x.react(&sent.messages[0], Some("👍")).await?;
    x.react(&sent.messages[0], None).await?; // Unlike this post.
    Ok(())
}
```

## Setup and authentication

Create an X developer application with Account Activity webhook access and the
user-context OAuth scopes needed for posting, likes and DMs. Account access, endpoint
entitlements, subscription provisioning and cost controls belong to the host. Supply
the authenticated account's numeric ID, user access token and consumer secret.
An app-only bearer token cannot perform these user-context operations. Supply a
host-owned `TokenProvider` for expiring access tokens; Channelkit does not store
refresh tokens or create OAuth subscriptions.

### Verify Account Activity webhooks

A GET `crc_token` challenge returns the required HMAC response. POST Account Activity
webhooks verify `x-twitter-webhooks-signature` over raw bytes and require the exact
`for_user_id`. Like X's protocol, these POST signatures have no timestamp; retain
semantic deduplication in the host across retries/restarts. Ignore self-authored events.
Public input includes mentions/replies to the account, using full extended text when
available; private input validates the recipient. Favorite events on the account's
posts become positive reaction feedback. Unlikes are not fabricated from missing events.

## Identity and operations

| Destination | Channel | Thread | Send operation |
| --- | --- | --- | --- |
| Public thread | `public` | Root post ID | `post` replies to the root |
| Specific public post | `public` | Root post ID | `reply` uses the saved message |
| Direct message | `dm:PEER_USER_ID` | None | Send privately to that peer |

If an Account
Activity payload omits `conversation_id_str`, the inbound post becomes the local root;
a host needing a complete canonical conversation can hydrate that ID before routing.
Group/encrypted
X Chat conversations use a different protocol and are unsupported here.

### Supported output

Public posting/deletion and private text delivery use API v2. Text and Markdown are
sent as text, and static cards render as text; interactive buttons and media are
unsupported. Platform text/weighted-length and account-tier rules remain authoritative;
the adapter does not truncate or silently split a post. Streaming uses core's bounded
buffer. X edits create a new post ID and cannot satisfy the current in-place edit
contract, so edit is unsupported. Native history and typing are also unsupported.

Reactions are likes: thumbs up/heart/`like` aliases add a public like; `None` removes
that account's like. Other emoji and DM reactions are unsupported. Only public post
deletion is supported. API errors are sanitized, and unknown acceptance is not retried.

## Verification

```sh
cargo test -p channelkit-x
```

The local suite covers CRC, signed public/private input, self filters,
reply destinations, likes and deletion over real loopback HTTP, and ambiguous sends.
Live API entitlement, designated public/DM recipients, X-origin events and remote
readback remain required before claiming live-provider support.

## References

[Chat SDK X semantics](https://chat-sdk.dev/adapters/official/x),
[X Account Activity](https://docs.x.com/x-api/account-activity/introduction),
[X webhook setup](https://docs.x.com/x-api/account-activity/quickstart), and
[X API reference](https://docs.x.com/x-api/overview).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).
