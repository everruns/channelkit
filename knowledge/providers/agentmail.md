---
type: Interface Contract
title: AgentMail email
---
# AgentMail email

Email is a typed transport, preserving its envelope and text/HTML alternatives.
It is not flattened into streamed chat output. The host owns provider accounts,
inbox bindings, durable intake, bounded batch triage, authorization, rendering and
recovery. See the [provider guide](../../crates/channelkit-agentmail/docs/agentmail.md).

## Verify the sender separately

Signature verification authenticates delivery from the provider, not the sender.
Provider authentication and security fields are evidence for host admission.
Plus recipients share one inbox identity and never constitute user identity.
Definite rate limits and unknown acceptance have distinct outcomes; there is no
automatic send retry. Replies disable reply-all and keep the provider subject.

## Verification

AgentMail first shipped in Rust alpha.7. Live self-inbox plus
delivery, multipart alternatives and duplicate-send protection passed; actual
provider-origin signed webhooks remain a separate qualification gate. See
[release status](../operations/status.md).

The live polling API requires UTC timestamps ending in `Z`; equivalent RFC 3339
`+00:00` values are rejected. The adapter normalizes that spelling at the wire
boundary. Contract and designated-inbox live tests cover polling as well as sends.
