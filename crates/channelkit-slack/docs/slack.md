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
