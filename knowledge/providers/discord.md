---
type: Provider
title: Discord contracts
---
# Discord contracts

**Interaction deadlines and Gateway sessions.** See the [Discord guide](../../docs/discord.md) for setup and examples.

Keep Gateway dispatches behind an authenticated host connection. Complete a deferred command using the original message and its private interaction token. Test expiry and missing context without falling back to a public post.

Run `cargo test -p channelkit-discord` for local contracts. See
[verification status](../operations/status.md) and [trust boundaries](../security/threat-model.md).

## Generated UI

Rich UI uses an embed and up to five rows of buttons or select menus. Message forms, button confirmations and independent button values fail before sending. Edits clear stale embeds and controls. See the [rendering matrix](../../docs/ui.md).

Discord embeds use a host-approved image URL and a visible title for each
image. Image embeds share the message budget with the text description.
See [chart delivery](../../docs/charts.md) for the opt-in path.
