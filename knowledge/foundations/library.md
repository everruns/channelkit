---
type: Architecture
title: Library ownership
---
# Library ownership

Channels is an in-process coordinator. It does not launch a server, database,
persistent queue, or recovery worker. Direct Adapter use is equally supported.
The host owns HTTP acceptance/acknowledgement, agents, permissions, durable state,
and restart recovery. Memory state, observed history, deduplication, active
conversations, and pending dispatch are bounded and transient.

Provider and installation scope every conversation/operation. A message timestamp
alone is not a cross-channel identifier. State hooks expose only subscriptions and
small application values. Typed `.data` is separate and set before handler registration.

One message handler is selected: direct, subscribed, new mention, first ordinary
filter, then fallback. Reactions/actions/commands/lifecycle never become model prompts
implicitly. Errors preserve source and ambiguous send outcomes. Cancellation is
cooperative; native streams close when their own cancellation token fires.

See [threat model](../security/threat-model.md) and [verification](../operations/testing.md).
