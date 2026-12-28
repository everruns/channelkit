---
type: Interface Contract
title: Slack adapter
---
# Slack adapter

HMAC verifies original bytes and bounded timestamp skew. JSON events and signed forms
share verification. The installation's workspace is checked before normalization.
Mention/message duplicates share a semantic ID. Sender names are untrusted input.

## Rich messages

A Slack receipt can correspond to native Block Kit or Markdown fallback.
Do not infer interactive controls from acceptance. Persist a decision separately
before replacing action rows. See [generated UI](../../docs/ui.md).

## Workspace identity

Typed token inspection discovers the actual workspace and bot user before an adapter
has a configured team. It uses the host's transport and API origin with no invented
identity, signing credential, cache or retry. The host binds the result to its own
installation; inbound data never chooses which credential to inspect.

Replies use the endpoint's token. Normal text and Markdown/card payloads are explicit.
Native streams require an eligible DM thread. Other targets use throttled post/edit output. Reactions,
user lookup, modern upload/download, history, status/title, edit/delete are explicit
operations. Media hosts are restricted; the shared transport never follows redirects.

## File transfers

Downloads cap the caller ceiling at 25 MiB instead of rejecting a larger host
budget; this preserves Everruns' default 25 MiB intake policy for small files and
keeps response reads bounded. Uploads retain their separate 20 MiB bound.
Downloads prefer Slack's explicit download URL and follow at most three explicit
redirects, revalidating the unchanged Slack file-host allowlist before every request.
Off-host, credential-bearing, downgraded and over-limit redirects fail before I/O.
External upload parameters use form encoding; channel-level completion omits the
optional thread timestamp rather than sending null. File metadata uses GET with an
encoded file ID. Live testing caught JSON upload-parameter rejection, null-thread
completion rejection, and POST file-lookup rejection; regression tests cover these
request contracts, threaded uploads, Unicode filenames, and query encoding.

## Lookup and history

User/bot lookups and thread replies use bounded GET query parameters, including
trusted provider calls. A live adopter read found Slack ignoring JSON parameters on these endpoints;
URL-encoded reads returned the requested bot/profile. A separate own-message probe
confirmed JSON thread reads fail with `invalid_arguments` while GET returns the
root; the live gate now checks that same thread through native history. The live Slack gate now
requires native bot-user lookup before posting. Query values are percent-encoded,
optional null values are omitted, and complex/oversized parameters fail before I/O.
History requests likewise omit absent cursor/thread arguments; explicit values are
preserved. Native history additionally retains each message's subtype, file and
unfurl context for host backfill policy, through the same context parser used by
signed ingress; private download URLs remain omitted. Neutral history projects
these parsed records without inventing host policy. Actorless system entries,
such as retention tombstones, are omitted without inventing an author or discarding
the rest of the page. Native binding live verification caught Slack rejecting null history
arguments. The CI smoke now reads its sent message through Adapter.history as well
as the narrowly scoped provider endpoint.

## Streaming and edits

Hosts that already drive a delivery loop can open, append and stop native streams
explicitly, retaining the serializable scoped message reference between calls.
Optional recipient context is sent only when supplied. Appends split without
truncation; failures retain the open reference and unknown/partial acceptance.
These operations start no worker, retry or cleanup task. The host owns authorization,
cumulative limits, closure on every terminal path and reconciliation after a crash;
closing then editing the same message permits guardrail retraction.
Edits split Markdown into native block bounds while replacing one known message.
Plain replacement explicitly clears old blocks. Only a definite Markdown refusal
permits one full plain replacement, within Slack's 40,000-character limit; larger
or multiple-message replacements fail without truncation. The host must choose a
bounded retraction notice when its replacement cannot fit. Cards retain actions.
Slack can normalize a plain edit into a native rich-text block. Live readback
requires the exact replacement text and accepts only its plain equivalent, rejecting
stale or additional block contents; empty blocks alone are not the provider's format.
Known-handle closure treats an already closed or removed message as settled, allowing
host recovery after a remote close/local-checkpoint gap. Permission failures and
ambiguous acceptance remain errors, with no automatic retry.
A definite first-chunk append refusal preserves its retry advice/rejection directly.
Only accepted-prefix or unknown append failures carry a partial marker; an open
stream reference alone is not evidence that an append was accepted.

## Ingress modes

Signed HTTP and host-authenticated Socket Mode envelopes share normalization. The
host owns the socket and ACK policy; public HTTP cannot select the trusted path.
Socket-only construction requires no HTTP signing secret and explicitly disables
both HTTP entry points; the host still owns the authenticated connection.
Ingress-only construction needs a signing secret and no bot token, for pre-OAuth
verification; outbound capabilities and requests stay disabled. The same public
signature primitive supports authenticating a challenge before host team resolution.
Typed context preserves files, legacy unfurls, surface/subtype and ephemeral source
references without retaining private download URLs. Semantic message IDs include the
channel while folding mention/message duplicates.

## Cards and actions

Native card actions have independent values and HTTPS links; bounded host metadata
is stamped on every split post. Private cards use an explicit requester. Their
verified response handles stay outside neutral events/context, redact diagnostics,
expire, and can only reach the pinned Slack hooks origin without bot Authorization.
Hosts encrypt persisted handles and own authorization and use-count limits.
Agent status/title use current methods and only fall back after `unknown_method`.
Markdown can fall back once after definite `invalid_blocks` refusal, preserving full
text and metadata; native cards never silently drop their buttons.
Rich `Content::Ui` messages map block for block to Block Kit (header, context,
section fields, table, markdown, divider, image, actions with style, value, link and
confirmation). A message that breaks a Slack rule (50 blocks, one table of 100 rows,
12,000 Markdown characters, label and text sizes) is sent as its Markdown fallback
before any write; later tables become Markdown blocks. One native payload refused with
`invalid_blocks` permits exactly one Markdown send. `settle_actions` reads a posted
message back and replaces only its actions block with a host note. The live gate posts
every block type and fails unless Slack keeps them native.
Download HTTP statuses are preserved as sanitized rejection codes. A transient live
failure was followed by a passing dedicated suite; no unproved cause is asserted.

## Split deliveries

Observed posting invokes the host for every accepted split part before another is
sent. Observer failures preserve the latest receipt and halt output. Grouped native
Markdown has a separate explicit 600,000-character budget, bounded notifications,
and a full-text plain fallback after definite refusal; coordinator defaults stay
unchanged. Upload options retain native/Markdown comments and an optional permalink.
OAuth provisioning, socket supervision, and stream rotation stay outside this increment.

See [verification status](../operations/status.md) and [threat model](../security/threat-model.md).

Explicit one-message posts retain a bounded host client message identifier. Their
formatting fallback must also fit one message; otherwise the definite refusal is
returned without splitting or truncation. Ordinary grouped delivery retains its
per-part observed receipts and full multi-message fallback.

## Generated UI

Use `UiBlock::Select` for static choices. Multi-select action values are JSON arrays. Use `post_ui_with_policy` with `RequireInteractive` to reject fallback before posting and propagate native refusals without a second send. See the [rendering matrix](../../docs/ui.md).
