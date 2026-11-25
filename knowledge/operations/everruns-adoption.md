---
type: Investigation
title: Everruns adoption prerequisites
---
# Everruns adoption prerequisites

Everruns already owns a shared channel host, session routing, durable delivery leases,
turn event projection and tenant-scoped authorization. Adoption should use `Adapter`
directly below that host, not introduce a competing `Channels` coordinator. Keep
agents, storage, OAuth consent, installation lifecycle and recovery in the consumer.
See [library ownership](../foundations/library.md) and
[Everruns' channel architecture](https://github.com/everruns/everruns/blob/81a8f6922cd21b5495d3e322e1338e22ce0f4eba/knowledge/integrations/channels.md).

## Native file intake budget

Everruns passes a 25 MiB per-file intake ceiling. Slack download treats its argument
as a ceiling, capped by the library at 25 MiB, rather than rejecting a larger host
budget before reading even a tiny file. The live adopter flow exposed that
mismatch; a focused regression and the live Slack upload/readback check exercise
the host's budget. This does not change upload limits or host egress ownership.

## Initial upstream increment

Everruns consumes one event at a time and owns delivery cadence, cancellation,
guardrail replacement and restart recovery. A single stream-consuming call cannot
give it a checkpointable native stream handle before consuming that source.
The Slack adapter therefore exposes explicit start/append/stop operations with
optional recipient context. The returned scoped message reference is serializable;
the host owns its persistence. Closing and then editing that same message supports
consumer-owned retraction. No task, destructor, database or retry is added.

The [incremental-stream HTTP tests](../../crates/channelkit-slack/tests/incremental_stream.rs)
exercise exact wire payloads, recipient omission, round-trip handle serialization,
scope/target/size refusals, Unicode splitting, and unknown/partial outcomes without
automatic retries. These are synthetic loopback tests, not provider-origin or
production-adopter proof. The existing one-shot stream remains available and retains
its existing consumption/lifetime policy.

## Provider prerequisites added

- Bounded host-authenticated Socket Mode and signed HTTP share normalization;
  socket supervision stays with the host. Native context retains file/unfurl,
  surface/subtype and private interaction references.
- Bounded message metadata, independent action values, HTTPS link buttons,
  private cards and resolved-card replacement use typed Slack extensions. Private
  response credentials stay separate from neutral events and display context.
- Current agent status/title APIs fall back only on definite unknown-method refusal.
  Download failures retain sanitized HTTP status for diagnosis.

The [ingress tests](../../crates/channelkit-slack/tests/ingress_context.rs) and
[message-option tests](../../crates/channelkit-slack/tests/message_options.rs) cover
these contracts through signed fixtures and actual loopback HTTP. Provider-native
clicks, Socket Mode reconnects and an Everruns deployment remain consumer qualification.

## Receipt and rendering integration

The consuming host needs each accepted split part before another part is sent.
`ReceiptObserver` and Slack's observed posting methods provide that checkpoint seam;
a callback failure retains the just-accepted reference and prevents the next send.
The library contains no output ledger or durable retry worker.

Slack-native grouped Markdown preserves the adopter's larger, explicit reply budget
without increasing ordinary coordinator output bounds. Native upload comments and
file receipts are also explicit typed options. Hosts retain mention authorization,
notification policy, encrypted private interaction credentials, and reconciliation.
See the [Slack guide](../../crates/channelkit-slack/docs/slack.md).

## Published consumer primitives

Rust alpha.3 includes typed token identity discovery, bounded retraction edits and
honest first-append retry advice. The consuming host keeps its own installation
identity and verifies the actual token workspace before output, including during
credential rotation. Known-stream cleanup can be replayed without repeating content.
See the owning [publication evidence](status.md#rust-alpha3-publication-november-24-2026).

## Remaining consumer migration work

- Integrate the typed provider primitives while retaining consumer formatting,
  mention safety, destination authorization, reaction mapping and media limits.
- Extend the consumer's delivery outcomes/checkpoints before adopting writes:
  retain all accepted references, rate-limit advice and unknown acceptance. Never
  translate `DeliveryUnknown` into an automatically retryable transport error.
- Qualify HTTP and Socket Mode intake, all Slack surfaces, explicit/scheduled posts,
  both consumer data planes and restart behavior before adding another provider.

## Evidence boundary

The disposable [contract consumer](../../scripts/everruns_consumer.py) passed against
Everruns `81a8f6922cd21b5495d3e322e1338e22ce0f4eba` while preparing this increment.
It exercises Slack/WhatsApp actor/message/routing mappings and leaves that checkout
unchanged. It does not exercise the new stream API, real agent turns, tenant storage,
native Slack events or deployment. Run it again for the frozen adoption candidate.

The incremental API and receipt seam are available in the qualified Rust
`0.1.0-alpha.2` registry release. This publication does not complete the consuming
Everruns migration. See [Slack contracts](../providers/slack.md),
[verification layers](testing.md), [current evidence](status.md), and
[release process](release.md). Other providers need separate consumer qualifications;
their presence in the source tree is not an Everruns support claim.

## Native history policy increment

The server cutover identified a remaining policy gap: neutral messages do not carry
Slack subtypes, so they cannot preserve Everruns' exclusion of system/file-share
backfill entries. A native history extension now pairs normalized messages with
the same safe typed context as authenticated ingress. Requests, pagination response
parsing and private URL omission remain in Channelkit; the host retains filtering,
its history window and truncation notice. Loopback regression covers subtype and
file context. These primitives and single-message Markdown posting are published
in Rust alpha.4; exact registry/source/docs and isolated consumption are verified.
Full server migration, native interactions and deployed-host qualification remain
consumer gates.

## Legacy read encoding

Live adopter inspection found that Slack ignores JSON parameters on user and bot
identity reads and rejects JSON thread reads. Native lookup, thread history and
trusted provider calls now use bounded GET
queries; form/query reads returned the requested identity while the previous JSON
read did not. The live gate requires bot-user lookup and native history of its own posted root. Signed fixtures
and unrelated message API checks had not exercised this contract. The correction is
published and independently read back in Rust alpha.5; see the owning
[publication evidence](status.md#rust-alpha5-publication-november-24-2026).
Final consumer parity and deployed-host qualification remain separate gates.
