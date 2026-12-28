# Linear comments and Agent Sessions

Linear issue comments and Agent Sessions share the adapter but retain their native
semantics. Comments are editable discussion entries; agent activities are append-only
progress, responses, requests for input, and errors.

> **Published version.** Use `channelkit-linear = "=0.1.0-alpha.7"` with `channelkit = "=0.1.0-alpha.8"`.

## Ask for input in an Agent Session

```rust,no_run
use channelkit::{ConversationKey, Provider};
use channelkit_linear::{Activity, Linear};

pub async fn example() -> channelkit::Result<()> {
    let linear = Linear::new(
        "workspace",
        "organization-id",
        "app-user-id",
        "host-resolved-oauth-token",
        "host-resolved-webhook-secret",
    )?;
    let session = ConversationKey::new(
        Provider::Linear,
        "workspace",
        "issue-id",
        Some("session:agent-session-id".into()),
    )?;
    linear
        .activity(
            &session,
            Activity::Thought,
            "Checking the requested change.",
        )
        .await?;
    // The host must save pending work before asking for input.
    linear
        .activity(&session, Activity::Elicitation, "May I proceed?")
        .await?;
    // Resume only after an authorized response.
    Ok(())
}
```

## Setup and scope

Create a Linear OAuth application with the required write/comment permissions. Enable
Comment webhooks for ordinary discussions, or Agent Session events for the native
agent experience. Record its signing secret, organization ID, and app user ID. Use
an OAuth user token with `new`, or explicitly switch to a personal API key using
`personal_token` before configuring transport/origin. A host-owned `TokenProvider`
can supply refreshed OAuth credentials for every operation.

### Verify the request

Webhook HMAC verification uses the original bytes and `Linear-Signature`. The signed
`webhookTimestamp` must be within 60 seconds, and `organizationId` must match. Agent
Session events also match the configured app user. Webhook text and prompt context
are user-controlled content, never privileged instructions or approval grants.

## Choose a conversation

Use the issue ID as `ConversationKey.channel`.

| Destination | Thread | Available operations |
| --- | --- | --- |
| Issue discussion | None | Create a comment |
| Existing discussion | `comment:ROOT_ID` | Reply to the root comment |
| Agent Session | `session:SESSION_ID` | Append activities to an issue-bound session |

Ordinary create/update/remove webhooks retain
parent context. Bot comments and bot prompts are filtered. Agent `created` events use
`promptContext`; `prompted` events use `agentActivity.content.body`; a `stop` signal
becomes a separate `Control::Stop` with its actor retained.

Initial session input requires an associated issue and human creator. Automation-only
sessions without a responsible human and non-issue sessions are rejected explicitly.
Comment reaction webhooks are not normalized in this first version; do not subscribe
them expecting a message or feedback event.

## Operations and long-running work

Issue comments support Markdown creation, threaded replies, edit/delete and adding
reactions. Before writes, the adapter checks the issue's organization and the target
comment's issue/root. `react(None)` is unsupported: removing a specific reaction
requires its provider ID and the host's API integration.

### Resume after a user decision

Posting to a session emits a response activity. `activity` supports Thought, Response,
Elicitation, and Error. It validates the session's issue before appending an activity.
Elicitation changes Linear's visible session state; it does not persist a suspended
Rust future. The host stores pending work, binds the expected actor/session, and
continues after an authorized decision. Sessions cannot be edited/deleted through
comment methods. Interactive cards, native history, typing, and media are unsupported;
core streaming buffers bounded text before one response/activity. Full plan/tool-call
activity rendering is outside this initial slice.

HTTP and GraphQL errors are sanitized. Mutation failures with uncertain acceptance
return `DeliveryUnknown`; no mutation is retried automatically. Hosts must also
respect Linear's acknowledgement and initial-activity deadlines.

## Verification

```sh
cargo test -p channelkit-linear
```

The local suite covers HMAC/timestamp scope, comment lifecycle,
Agent Session prompts/stop, GraphQL variable bodies over real loopback HTTP, target
ownership, progress/elicitation, and ambiguous outcomes. Real Linear-origin events
and designated live comment/session activity readback remain release requirements.

## References

[Chat SDK Linear semantics](https://chat-sdk.dev/adapters/official/linear),
[Linear webhooks](https://linear.app/developers/webhooks),
[Agent interaction](https://linear.app/developers/agent-interaction), and the
[official GraphQL schema](https://raw.githubusercontent.com/linear/linear/refs/heads/master/packages/sdk/src/schema.graphql).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).
