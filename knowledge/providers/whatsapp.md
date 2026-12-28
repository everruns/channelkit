---
type: Interface Contract
title: WhatsApp adapter
---
# WhatsApp adapter

Official Business Cloud API only, currently v25.0. The GET verification token is
separate from POST app-secret HMAC. Decode full batches for the configured business
phone ID. Text/media, actions, reactions, statuses, and identity-change controls are
separate values. Unknown event types are no-ops.

## Replies and media

Replies check the source's customer-service window and quote its message. Templates
are explicit and never automatic fallback. Media is bounded and lazy. Typing marks
read explicitly. Editing, deletion, native history, and progressive edits are unsupported.
Phone and business-scoped identities are accepted; persistent alias continuity is
host-owned. Observed history and streamed buffers never imply durable state.

See [verification status](../operations/status.md) and [library ownership](../foundations/library.md).

## Generated UI

Rich UI supports three reply buttons or a single-select list of up to ten rows within the interactive body limit. The selected row ID maps back through `Ui::submission`. Multiple selects, forms, confirmations and independent button values are unsupported. See the [rendering matrix](../../docs/ui.md).
