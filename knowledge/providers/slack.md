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
Socket Mode, OAuth provisioning, and stream rotation are not in this development snapshot.

See [verification status](../operations/status.md) and [threat model](../security/threat-model.md).
