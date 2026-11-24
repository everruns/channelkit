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

## Remaining migration work

- A bounded explicitly host-authenticated Slack event projection for Socket Mode,
  sharing normalization with signed HTTP without an HTTP verification bypass.
  Socket connection ownership remains in the host.
- Preserve Slack-native attachment/unfurl descriptions, source/surface context and
  private interaction container references where the neutral model loses information.
- Qualify typed message options for correlation metadata, independent action values,
  links and private/ephemeral cards. Host policies and session IDs stay outside the
  provider API. The current raw API escape hatch alone does not prove integration.
- Preserve actual consumer formatting, mention safety, target authorization,
  status/title compatibility, reaction mapping, media boundaries and permissions.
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

The source-only incremental API is not a published alpha feature until a later
qualified release contains it. See [Slack contracts](../providers/slack.md),
[verification layers](testing.md), [current evidence](status.md), and
[release process](release.md). Other providers need separate consumer qualifications;
their presence in the source tree is not an Everruns support claim.
