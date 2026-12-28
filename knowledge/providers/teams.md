---
type: Provider
title: Microsoft Teams contracts
---
# Microsoft Teams contracts

**Signing keys, tenant and connector service URL.** See the [Microsoft Teams guide](../../docs/teams.md) for setup and examples.

Pin tenant, audience and service URL. Test stale keys, invalid endorsements and mismatched claims. Locally signed JWTs exercise validation only.

Run `cargo test -p channelkit-teams` for local contracts. See
[verification status](../operations/status.md) and [trust boundaries](../security/threat-model.md).

## Generated UI

Rich UI uses Adaptive Cards with fields, images, links, actions and one form or choice set. Submit data carries the action ID. `Ui::submission` checks form values against the saved snapshot. Independent button values and confirmations are unsupported. See the [rendering matrix](../../docs/ui.md).
