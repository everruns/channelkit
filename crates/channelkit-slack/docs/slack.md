# Slack integration

Receive Slack events over signed HTTP or an authenticated Socket Mode connection. Post in a channel, reply in threads and update cards as work progresses.

## Post to a channel

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey, Provider};
use channelkit_slack::Slack;

pub async fn example() -> channelkit::Result<()> {
    let slack = Slack::from_env("workspace-installation")?;
    let target = ConversationKey::new(
        Provider::Slack,
        "workspace-installation",
        "C123",
        None,
    )?;
    let receipt = slack
        .post(&target, Content::Markdown("**Hello from Rust**".into()))
        .await?;
    assert!(!receipt.messages.is_empty());
    Ok(())
}
```

| Environment variable | Purpose |
| --- | --- |
| `SLACK_BOT_TOKEN` | Authenticate bot operations |
| `SLACK_SIGNING_SECRET` | Verify incoming HTTP requests |
| `SLACK_TEAM_ID` | Bind the installation to a workspace |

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

### Verify the request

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

### Look up the workspace

`inspect_token(token, api_origin, transport)` returns the workspace and bot user
for an application-owned credential before constructing a scoped adapter. Use it
when setup has no workspace ID yet; bind the returned identity to your own
installation. This read performs no retry and does not authenticate inbound requests.
Provider failures use the same bounded, credential-redacting envelope parser.

### Files and authenticated downloads

Posting, editing/deleting bot-owned messages, reactions, user lookup, native paginated
history, modern external file uploads, and bounded authenticated downloads are supported.
External uploads send form-encoded filename/length parameters and omit `thread_ts`
for channel-level files. Downloads look up file metadata with `GET files.info`, then
fetch the validated private URL with a bounded authenticated request.
Downloads accept a nonzero caller ceiling and read at most the smaller of that
ceiling and `MAX_DOWNLOAD_BYTES` (25 MiB). A larger host ceiling does not reject a
small file or allocate that ceiling. Uploads retain their separate 20 MiB bound.
Downloads prefer `url_private_download` when supplied. The Slack adapter can follow
up to three explicit file redirects, including relative locations, but validates
HTTPS, port, userinfo and the same two approved Slack file hosts before every hop.
Credentials never reach an unapproved origin. The shared transport still follows no
implicit redirects; response URLs and unrelated provider calls gain no redirect mode.

### Edit a message

Text and Markdown differ explicitly. Cards map to Block Kit with notification fallback.
Edits replace one known message. Markdown uses bounded native blocks; plain text
explicitly removes prior blocks. A definite `invalid_blocks` refusal permits one
full in-place plain replacement up to 40,000 characters, never a truncated fallback
or an extra post. Unrepresentable replacements return an error; a host retracting
unsafe output must choose a bounded replacement notice. Card actions are preserved.

### Handle a stopped stream

Stopping a known stream that Slack reports already closed or removed is successful
cleanup. Permission and unknown-acceptance failures remain errors; no retry is started.
An append rejected before its first chunk is accepted returns the rate limit or
rejection directly. After an accepted prefix, or on unknown acceptance, it returns
partial delivery with the known stream reference. The host retains that handle and
must not replay a partially accepted append.
History requires matching channel-history scopes; commercially distributed non-Marketplace
apps can have tighter history rate limits. Pages/cursors are returned to the caller.

### Manage reactions

Use `Slack::remove_reaction(reference, emoji)` for native removal; Slack requires the
emoji name. `SentMessage::clear_reaction()` cannot infer it and returns Unsupported.
A repeated add reporting `already_reacted` is successful. Raw custom emoji names are
preserved. Common thumbs-up/down and heart values are mapped for outbound reactions.

### Choose a streaming mode

Native streaming is available for a DM thread with the required scopes. Other targets
use throttled post/edit Markdown output, returning all confirmed split-message references. Status/title operations are explicit Slack extensions
and conditional on the installation/agent surface. The application owns status policy,
progress narration, and stop authorization. Stop controls retain the native actor,
and missing stop actors are rejected. Status/title use `agents.sessions.*`, with
compatibility fallback only after Slack explicitly rejects an unknown method.
Unknown acceptance, permissions and rate limits do not trigger that fallback.
OAuth provisioning, a socket connection manager, stream rotation and a general
rich-progress DSL remain host or future concerns.

## Provider context and Socket Mode

`receive_with_context` verifies signed HTTP exactly like `Adapter::receive`, and
also returns typed `SlackEventContext`: channel kind, subtype, file descriptions,
legacy attachment/unfurl fields, and private interaction container references.
Attachment-only unfurls and external-file descriptions are retained. Private file
download URLs and interaction response credentials do not enter this serializable
context or neutral events. Treat all display data and URLs as untrusted input.

### Receive Socket Mode envelopes

For an already authenticated host-owned Socket Mode connection, pass the original
envelope bytes to `receive_socket_mode`. It validates bounds, envelope shape and the
installation's workspace, and uses the same normalization as HTTP. The returned
envelope ID lets the host apply its own acceptance policy before ACK. This trusted
entry point must never be mounted as an unsigned public HTTP endpoint. Connection
opening, heartbeats, reconnects, durable intake and actor authorization stay in the host.
Construct a socket-only installation with `Slack::new_socket_mode(installation,
team, bot_token)` when no HTTP signing secret is configured. It supports outbound
operations and trusted envelopes while refusing both signed HTTP entry points.
No app token, fake signing secret or connection worker enters the library.
Message/mention semantic IDs include channel and timestamp, so duplicate delivery
folds without conflating equal timestamps in different channels.

## Generated UI and action updates

Use `Ui::new` to derive notification and fallback text from the same blocks.
Preview the Slack payload locally before posting.

```rust
use channelkit::{Ui, UiBlock};
use channelkit_slack::ui_payloads;

fn main() -> channelkit::Result<()> {
    let ui = Ui::new(vec![UiBlock::Heading("Release 42".into())])?;
    let payloads = ui_payloads(&ui)?;
    assert_eq!(payloads[0]["blocks"][0]["type"], "header");
    Ok(())
}
```

Send `Content::Ui(ui)` or call `Slack::post_ui` for options and a receipt observer.
Oversized layouts can degrade to Markdown. A definite `invalid_blocks` refusal
can trigger a Markdown retry. A receipt alone cannot prove buttons appeared.
After authorizing and saving a decision, use `settle_actions` with the saved
message reference. It reads back the message, removes every action row and
appends a context note. Keep the decision even if the edit fails.

[See a rendered report and inspect its payload](https://github.com/everruns/channelkit/blob/main/docs/ui.md).

## Host correlation and native cards

`post_with_options` adds bounded `SlackMessageMetadata` to every split part and
retains all confirmed receipt references on failure. `SlackCard`/`SlackButton` add
independent action IDs and values plus HTTPS link buttons without changing generic
Channelkit cards. Native bounds are enforced before sending. An explicit
`invalid_blocks` refusal of Markdown permits one complete plain-text alternative
with its correlation metadata retained. Cards never lose actions to this fallback,
and unknown acceptance never triggers a second post. `post_card` returns a
receipt; `edit_card` rewrites that message. Cards retain notification fallback text.

```rust,no_run
use channelkit::ConversationKey;
use channelkit_slack::{Slack, SlackButton, SlackCard, SlackPostOptions};

pub async fn example(
    slack: &Slack,
    target: &ConversationKey,
) -> channelkit::Result<()> {
    let card = SlackCard {
        title: Some("Approval needed".into()),
        text: "May I apply the requested change?".into(),
        actions: vec![SlackButton {
            action_id: "approve".into(),
            label: "Approve".into(),
            value: Some("host-owned-pending-action-key".into()),
            url: None,
        }],
    };
    let receipt = slack
        .post_card(target, &card, &SlackPostOptions::default())
        .await?;
    slack
        .edit_card(
            &receipt.messages[0],
            &SlackCard {
                title: None,
                text: "Decision recorded.".into(),
                actions: vec![],
            },
        )
        .await?;
    Ok(())
}
```

### Replace a private message

`post_ephemeral` addresses a host-authorized requester in the scoped conversation.
Slack cannot edit an ephemeral post with `chat.update`: on a later verified private
interaction, `SlackIngress.interaction_response` supplies a separate `SlackResponseUrl`
for `replace_ephemeral`. The handle is installation-scoped, expires after thirty
minutes, redacts Debug output, and validates Slack's exact HTTPS hooks host on use.
The request contains no bot Authorization header and follows no implicit redirects.
If persisted, serialize this credential **only into encrypted host storage**, never
model input, logs, ordinary event context or client state. The host enforces Slack's
response-use limit and requester/pending-action authorization before replacing a card.
No helper converts a button or response URL into an approval grant.

Download failures retain the HTTP status as a sanitized `media_http_STATUS` rejection
code, without logging private URLs, headers or bodies. Reads still enforce the
same byte/origin bounds and redirect policy.

## Host-driven incremental streams

Use `start_stream`, `append_stream` and `stop_stream` when your application already
drives its own event loop. `start_stream` returns a serializable `MessageRef`, scoped
to this adapter's installation and DM thread. Supply optional `StreamRecipient`
user/team context where the installation requires it. These methods have no automatic
fallback; unsupported targets fail before sending. Keep `Adapter::stream` for a single
bounded source with library-owned stream consumption.

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey};
use channelkit_slack::{Slack, StreamRecipient};

pub async fn example(
    slack: &Slack,
    target: &ConversationKey,
) -> channelkit::Result<()> {
    let recipient = StreamRecipient {
        user_id: "U123".into(),
        team_id: Some("T123".into()),
    };
    let stream = slack.start_stream(target, Some(&recipient)).await?;
    // Persist this reference in your own delivery checkpoint before continuing.
    slack
        .append_stream(&stream, "Working on the answer.")
        .await?;
    slack.stop_stream(&stream).await?;
    // Closing before editing lets a host replace text retracted by its own guardrail.
    slack
        .edit(&stream, Content::Markdown("The reviewed answer.".into()))
        .await?;
    Ok(())
}
```

The host owns lifetime, cumulative output bounds, cancellation, and closure on every
terminal path. Dropping a reference performs no I/O. Each append is bounded by
`MAX_OUTPUT_BYTES` and split at 12,000 Unicode characters without dropping text;
empty appends make no request. After an accepted prefix or uncertain acceptance, a failed append returns
`PartialDelivery` with the open reference and underlying cause. The reference proves the stream was opened,
not that every appended byte was accepted. Unknown starts/stops and partial appends
must be reconciled instead of blindly repeated. These methods do not provide an
exactly-once delivery guarantee or stream rotation.

## Host-owned split receipts and large Markdown

`post_observed` calls a `ReceiptObserver` after each accepted part and before sending
another. A host persists the scoped message reference in that callback. Callback
failure stops further output and returns `PartialDelivery`, including the newly
accepted reference. Neither the observer nor this adapter starts a recovery task.
A host must reconcile interrupted/unknown operations rather than repeat all parts.

`post_markdown` groups up to fifty 12,000-character blocks per Slack message,
with a 3,000-character notification fallback and at most 600,000 source characters
(2,400,000 UTF-8 bytes). Its optional observer has the same receipt contract. These
explicit bounds do not increase the coordinator's ordinary output budget. Hosts
still authorize/neutralize mentions and limit cumulative output. Unrepresentable
fence headers become literal text before any write. After a definite `invalid_blocks`
refusal, large Markdown falls back in bounded 40,000-character plain parts instead
of letting Slack truncate it; metadata and accepted references survive that path.

### Send exactly one message

Use `post_markdown_single` for an explicit action whose outcome must be one message.
It accepts the same metadata options and an optional stable `client_msg_id` selected
by the host. A plain fallback is sent only if the full content fits one post. This
identifier is correlation data, not a guarantee of provider-side exactly-once delivery;
the host must still reconcile unknown acceptance.

### Attach a file comment

`upload_with_options` returns a `SlackUploadedFile` with its ID and optional permalink.
`SlackUploadOptions` carries either a native initial comment or a Markdown-block
comment, never both. Native comments are bounded to 40,000 characters and Markdown
comments to 12,000; the host owns mention safety. Reservation, byte upload and
completion are never automatically repeated. The full live API command exercises
native comment acceptance and file-byte readback; Markdown comment rendering and
provider-origin interactions still require consuming-host qualification.

## Installation-time signed ingress

`Slack::new_ingress(installation, team, signing_secret)` needs no bot token.
It supports the same signed HTTP and trusted Socket Mode normalization; outbound
capabilities are unsupported and outbound methods fail before I/O. After OAuth,
construct a credentialed adapter with the same stable installation identity.
`verify_signature` exposes the provider's original-byte/timestamp verification
when a host must authenticate an installation challenge before resolving its team.
Pass the host's trusted UTC clock, never a timestamp chosen by the requester.
Neither operation acknowledges durable application acceptance.

## Native history policy

Use `Slack::history_with_context` when a host needs Slack subtypes, files or legacy
unfurls to decide which records belong in a conversation's backfill. Each record
pairs its normalized message with `SlackEventContext`; private download URLs are
omitted. The host still owns page limits, truncation notices, bot/subtype filtering
and exclusion of the input that triggered backfill. `Adapter::history` uses this
same parser and returns neutral messages. Actorless system entries such as Slack
retention tombstones are omitted without inventing an author; they do not discard
the rest of the page.

### Encode read parameters

User/bot lookup and thread-history parameters are encoded in bounded GET queries. This also applies
to trusted `api_call("users.info", ...)` and `api_call("bots.info", ...)` and `api_call("conversations.replies", ...)` reads;
Slack ignores JSON parameters for these endpoints. Scalar values are supported,
absent null options are omitted, and nested or oversized parameters fail before I/O.

## Verifying an integration

```sh
cargo test -p channelkit-slack
```

The full designated Slack smoke also posts a native card, reads back its independent
action value, HTTPS link and correlation metadata, edits it, and cleans it up. This
is API acceptance/readback evidence, not a real user's click or private-card proof.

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

## References

[Slack request verification](https://docs.slack.dev/authentication/verifying-requests-from-slack/),
[posting](https://docs.slack.dev/reference/methods/chat.postMessage/), and
[history limits](https://docs.slack.dev/reference/methods/conversations.replies/),
[external uploads](https://docs.slack.dev/reference/methods/files.getUploadURLExternal/), and
[file metadata](https://docs.slack.dev/reference/methods/files.info/).

Actor payload reference: [native stop event](https://docs.slack.dev/reference/events/agent_session_stopped/).

## Generated UI in the source tree

Use `UiBlock::Select` for static choices. Multi-select action values are JSON arrays. Use `post_ui_with_policy` with `RequireInteractive` to reject fallback before posting and propagate native refusals without a second send.
