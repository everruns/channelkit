# Slack integration

## Constructing the adapter

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey, Provider};
use channelkit_slack::Slack;
# async fn example() -> channelkit::Result<()> {
let slack = Slack::from_env("workspace-installation")?;
let target = ConversationKey::new(Provider::Slack, "workspace-installation", "C123", None)?;
let receipt = slack.post(&target, Content::Markdown("**Hello from Rust**".into())).await?;
assert!(!receipt.messages.is_empty());
# Ok(()) }
```

Required environment: `SLACK_BOT_TOKEN`, `SLACK_SIGNING_SECRET`, `SLACK_TEAM_ID`.
Missing credentials are errors. Explicit constructors are available for hosts that
resolve encrypted installation credentials themselves. Tokens are never included in
Debug output. Inject a transport to use an existing egress boundary or test server.

## Installation and ingress

Create a Slack app, install it into the intended workspace, and invite its bot to
the designated channel. `Slack::manifest(webhook_url)` generates baseline scopes and
event subscriptions. Enable interactivity separately with the consuming application's
interaction route. Commands need their own Slack command configuration. For native agent controls,
subscribe explicitly to `agent_session_stopped`, `agent_session_title_changed`, and
`app_context_changed` in your agent-enabled installation; the baseline manifest
only subscribes ordinary bot events. The application
must expose HTTPS and map its raw request body and headers to `WebhookRequest`.

Verification checks the HMAC over original bytes and a five-minute clock window.
JSON Events API requests and form-encoded command/action requests are supported.
The adapter validates the configured workspace before emitting events. Never deserialize
or reserialize a signed body before verification. Return the `Ingress.response` only
after your application's acceptance policy succeeds; provider deadlines still apply.

Mentions and duplicate ordinary message envelopes for the same channel/timestamp
share a semantic event ID. Bot messages are filtered. Attachment-only messages are
kept. Reactions, actions, commands, updates/deletes, and agent controls have separate
routes. Unknown event types are no-ops.

## Operations and capabilities

Posting, editing/deleting bot-owned messages, reactions, user lookup, native paginated
history, modern external file uploads, and bounded authenticated downloads are supported.
External uploads send form-encoded filename/length parameters and omit `thread_ts`
for channel-level files. Downloads look up file metadata with `GET files.info`, then
fetch the validated private URL with a bounded authenticated request.
Text and Markdown differ explicitly. Cards map to Block Kit with notification fallback.
History requires matching channel-history scopes; commercially distributed non-Marketplace
apps can have tighter history rate limits. Pages/cursors are returned to the caller.

Use `Slack::remove_reaction(reference, emoji)` for native removal; Slack requires the
emoji name. `SentMessage::clear_reaction()` cannot infer it and returns Unsupported.
A repeated add reporting `already_reacted` is successful. Raw custom emoji names are
preserved. Common thumbs-up/down and heart values are mapped for outbound reactions.

Native streaming is available for a DM thread with the required scopes. Other targets
use throttled post/edit Markdown output, returning all confirmed split-message references. Status/title operations are explicit Slack extensions
and conditional on the installation/agent surface. The application owns status policy,
progress narration, and stop authorization. Stop controls retain the native actor,
and missing stop actors are rejected. This snapshot does not include Socket Mode,
OAuth provisioning, stream rotation, or a general rich-progress DSL; see the capability
inventory before relying on them.

### Host-driven incremental streams

Use `start_stream`, `append_stream` and `stop_stream` when your application already
drives its own event loop. `start_stream` returns a serializable `MessageRef`, scoped
to this adapter's installation and DM thread. Supply optional `StreamRecipient`
user/team context where the installation requires it. These methods have no automatic
fallback; unsupported targets fail before sending. Keep `Adapter::stream` for a single
bounded source with library-owned stream consumption.

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey};
use channelkit_slack::{Slack, StreamRecipient};
# async fn example(slack: &Slack, target: &ConversationKey) -> channelkit::Result<()> {
let recipient = StreamRecipient { user_id: "U123".into(), team_id: Some("T123".into()) };
let stream = slack.start_stream(target, Some(&recipient)).await?;
// Persist this reference in your own delivery checkpoint before continuing.
slack.append_stream(&stream, "Working on the answer.").await?;
slack.stop_stream(&stream).await?;
// Closing before editing lets a host replace text retracted by its own guardrail.
slack.edit(&stream, Content::Markdown("The reviewed answer.".into())).await?;
# Ok(()) }
```

The host owns lifetime, cumulative output bounds, cancellation, and closure on every
terminal path. Dropping a reference performs no I/O. Each append is bounded by
`MAX_OUTPUT_BYTES` and split at 12,000 Unicode characters without dropping text;
empty appends make no request. A failed append returns `PartialDelivery` with the
open reference and underlying cause. The reference proves the stream was opened,
not that every appended byte was accepted. Unknown starts/stops and partial appends
must be reconciled instead of blindly repeated. These methods do not provide an
exactly-once delivery guarantee or stream rotation.

## Verifying an integration

Use a dedicated test channel and exercise authentication, formatted post/readback,
edit, reaction add/removal, and file upload/download with byte equality. Remove only
messages and files created by that run. Channelkit's live CI exercises those API
operations when the Slack adapter changes. A successful outbound suite does not prove
your host receives Slack-origin messages or authorized button actions: verify those
through the host's reachable ingress and acceptance boundary separately.

## Troubleshooting

- Authentication: check app signing secret, raw bytes, timestamp, and server clock.
- `not_in_channel`: invite the bot to the designated channel; a live gate fails here.
- `missing_scope`: update the manifest/scopes and reinstall. Adding a secret is insufficient.
- Rate limit: honor bounded retry advice for safe operations. Unknown send acceptance is
  returned honestly and never automatically retried.
- A 2xx response without a message timestamp cannot confirm delivery.

References: [Slack request verification](https://docs.slack.dev/authentication/verifying-requests-from-slack/),
[posting](https://docs.slack.dev/reference/methods/chat.postMessage/), and
[history limits](https://docs.slack.dev/reference/methods/conversations.replies/),
[external uploads](https://docs.slack.dev/reference/methods/files.getUploadURLExternal/), and
[file metadata](https://docs.slack.dev/reference/methods/files.info/).

Actor payload reference: [native stop event](https://docs.slack.dev/reference/events/agent_session_stopped/).
