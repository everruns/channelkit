---
type: Interface Contract
title: Slack adapter
---
# Slack adapter

HMAC verifies original bytes and bounded timestamp skew. JSON events and signed forms
share verification. The installation's workspace is checked before normalization.
Mention/message duplicates share a semantic ID. Sender names are untrusted input.

Replies use the endpoint's token. Normal text and Markdown/card payloads are explicit.
Native stream support is conditional on a DM thread; other targets buffer. Reactions,
user lookup, modern upload/download, history, status/title, edit/delete are explicit
operations. Media hosts are restricted; redirects are never followed by default.
External upload parameters use form encoding; channel-level completion omits the
optional thread timestamp rather than sending null. File metadata uses GET with an
encoded file ID. Live testing caught JSON upload-parameter rejection, null-thread
completion rejection, and POST file-lookup rejection; regression tests cover these
request contracts, threaded uploads, Unicode filenames, and query encoding.
History requests likewise omit absent cursor/thread arguments; explicit values are
preserved. Native binding live verification caught Slack rejecting null history
arguments. The CI smoke now reads its sent message through Adapter.history as well
as the narrowly scoped provider endpoint.
Hosts that already drive a delivery loop can open, append and stop native streams
explicitly, retaining the serializable scoped message reference between calls.
Optional recipient context is sent only when supplied. Appends split without
truncation; failures retain the open reference and unknown/partial acceptance.
These operations start no worker, retry or cleanup task. The host owns authorization,
cumulative limits, closure on every terminal path and reconciliation after a crash;
closing then editing the same message permits guardrail retraction.
Socket Mode, OAuth provisioning, and stream rotation are not in this development snapshot.

See [verification status](../operations/status.md) and [threat model](../security/threat-model.md).
