---
type: Provider
title: Discord contracts
---
# Discord contracts

The canonical behavior and limitations live in the packaged [discord guide](../../crates/channelkit-discord/docs/discord.md).
Provider tests verify signatures or host authentication, scope and bounded output;
external API contracts use real loopback HTTP with synthetic credentials.
No live proof is implied by fixtures. See [verification status](../operations/status.md)
and [trust boundaries](../security/threat-model.md).
