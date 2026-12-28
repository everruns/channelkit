# Microsoft Teams Bot Connector

The Teams adapter verifies Bot Connector activities and sends messages through a
pinned connector service URL. Tenant authorization and app installation remain host
responsibilities.

> **Source only.** Use the Channelkit checkout for this adapter. Live messaging setup remains incomplete.

## Send a message to a conversation

```rust,no_run
use channelkit::{Adapter, Content};
use channelkit_teams::{SigningKeys, Teams};
use std::sync::Arc;

pub async fn example() -> channelkit::Result<()> {
    let keys = SigningKeys::fetch(Arc::new(
        channelkit::http::ReqwestTransport::new()?,
    ))
    .await?;
    let teams = Teams::new(
        "tenant-install",
        "microsoft-app-id",
        "tenant-id",
        "https://smba.trafficmanager.net/teams",
        "host-resolved-connector-access-token",
        keys,
    )?;
    let conversation = channelkit::ConversationKey::new(
        channelkit::Provider::Teams,
        "tenant-install",
        "host-authorized-native-conversation-id",
        None,
    )?;
    teams
        .post(&conversation, Content::Text("Ready.".into()))
        .await?;
    Ok(())
}
```

## Setup and credentials

Provision the Microsoft application and Teams bot/channel, install it in a designated
tenant/conversation and configure your host's messaging endpoint. Supply its Microsoft
App ID, tenant ID and trusted service URL. The adapter never changes its destination
based on an arbitrary webhook URL. Different trusted service routes can use distinct
host installations. Obtain Bot Connector OAuth access tokens using the appropriate
Microsoft application credentials and `https://api.botframework.com/.default` scope.
Supply a host-owned TokenProvider for refresh; application client secrets, managed
identity and OAuth storage do not become Channelkit services.

### Refresh signing keys

`SigningKeys::fetch` reads Microsoft's pinned public JWKS URL with no bearer token,
no redirects and a bounded response. The host refreshes this key set at least every
24 hours and replaces it using `signing_keys`; unknown key IDs fail closed. Hosts
already caching trusted metadata can use `from_trusted_json`. Never populate this
from a request header, arbitrary URL, or request-provided JWKS. There is no validation
disable switch or Emulator token acceptance mode.

## Authentication and normalized input

Incoming Bearer JWTs must use RS256 and a trusted RSA key endorsed for `msteams`.
Verification checks signature, issuer, exact audience, expiry/not-before with the
standard five-minute skew, fresh signing keys, service URL claim/body, channel and
tenant. Keys and bodies are bounded. Parsing accepts no agent work or HTTP delivery;
the host applies acceptance policy and explicitly dispatches events.

### Route activities

Message, update/delete, explicit card action, and reaction add/remove activities are
normalized. Personal conversations become direct messages; mentions target the
configured bot identity. Self-authored activities are filtered. Message references
retain native conversation/activity IDs; thread must be absent. An inbound reaction
uses `replyToId` to target the original message; native `like` becomes `👍` for the
shared feedback projection. Buttons or likes are never permission grants.

### Check card actions

Adaptive Card Action.Submit data uses `action_id`; input supports that value and
Adaptive Card invoke `value.action.data.action_id`. Retain the source activity ID and
host pending-action state when requesting approval. Unknown invoke types are ignored
rather than fabricated as user messages. Authentication does not replace host-side
actor/conversation authorization.

## Output and limits

Text/Markdown and Adaptive Cards with explicit actions are supported. `reply` uses the
saved source activity as the native reply context. Edit/delete, typing, reaction add
and explicit reaction removal are implemented. Common thumbs-up and heart aliases map
to native `like` and `heart`; other reaction IDs are passed explicitly. Use `remove_reaction` with the original type.
Several reactions can coexist, so `react(None)` is ambiguous. Availability and rate limits remain provider controlled.

History, media transfer and native token streaming are unsupported in this initial
slice. Core streaming buffers bounded text before a single post/reply. The adapter
returns sanitized API errors and unknown send outcomes without automatic retries.

## Verification

```sh
cargo test -p channelkit-teams
```

The local suite generates RSA keys at runtime and tests actual signed
JWTs, all authentication claims, tenant/service boundaries, endorsements and stale
keys, plus REST cards/replies/reactions/edit/delete/typing over real loopback HTTP.
Live Microsoft token acquisition, Teams-origin activities and remote readback remain
release gates; local synthetic keys are not Microsoft-origin proof.

## References

[Chat SDK Teams semantics](https://chat-sdk.dev/adapters/official/teams),
[Microsoft Bot Connector authentication](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication),
[Teams reactions](https://learn.microsoft.com/en-us/microsoftteams/platform/agents-in-teams/agent-reactions),
and [Microsoft's reaction client](https://github.com/microsoft/teams.ts/blob/main/packages/api/src/clients/reaction/reaction.ts).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).

## Generated UI in the source tree

Rich UI uses Adaptive Cards with fields, images, links, actions and one form or choice set. Submit data carries the action ID. `Ui::submission` checks form values against the saved snapshot. Independent button values and confirmations are unsupported.
