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

## Scope and state

Provider and installation scope every conversation/operation. A message timestamp
alone is not a cross-channel identifier. State hooks expose only subscriptions and
small application values. Typed `.data` is separate and set before handler registration.

## Dispatch order

One message handler is selected: direct, subscribed, new mention, first ordinary
filter, then fallback. Reactions/actions/commands/lifecycle never become model prompts
implicitly. Errors preserve source and ambiguous send outcomes. Cancellation is
cooperative; native streams close when their own cancellation token fires.

## Generated messages

Construct `Ui` with `Ui::new` after validating application data. Validation rejects mismatched fallback text.
Use `UiDocument` for versioned generation and atomic local patches. Keep action IDs, destinations and
authorization in the host. The [renderer example](../../docs/ui.md) compares
native Slack payloads, fallback text and a separate application view.

## Host examples

The [durable HITL example](../../docs/hitl.md) demonstrates host-owned actor state
and approval/resumption using public adapters, serialized events/messages, and receipts.
Its persistence and actor logic stay in an unpublished example; no workflow engine
or DB dependency enters the core library.

The [HTTP/SQLite host example](../../docs/webhook-service.md) is an unpublished
consumer that owns a real server, SQL inbox/checkpoints and an explicit worker.
The policy checker traverses library dependency subtrees, including optional/test
dependencies, and rejects SQL drivers there while allowing example-owned storage.

See [threat model](../security/threat-model.md) and [verification](../operations/testing.md).
