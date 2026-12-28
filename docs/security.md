# Security boundaries

Provider authentication, replay protection and actor authorization are separate
checks. Your host decides who may use a tool, approve a request or post to a destination.

[Report a vulnerability privately](../SECURITY.md) · [Threat model](../knowledge/security/threat-model.md) · [Channel guides](README.md)

## Authenticate the input

| Input | Trust boundary |
| --- | --- |
| Signed webhooks | Preserve the original bytes. Use the adapter’s signature checks and a trusted clock where the protocol supports timestamps. |
| [Teams](teams.md) | Verify the Connector bearer token with trusted Microsoft keys and enforce the configured tenant and service URL. |
| [Slack Socket Mode](slack.md) and [Discord Gateway](discord.md) | Authenticate the connection in the host. Keep trusted dispatch methods off public HTTP routes. |
| [Web](web.md) | Authenticate the user and bind the session to the conversation in your host. |

A valid event can arrive more than once. GitHub and X webhook signatures lack a
signed timestamp. Deduplicate by scoped event identity even when a provider checks freshness.

## Before dispatch

1. Verify the original request bytes and select the expected provider and installation.
   Reject unknown providers. Keep tokens in the adapter or host secret manager.
2. Bind the actor to the conversation and requested operation. For approvals, match
   the pending action, requester, expiry and replay policy. A reaction alone grants no access.
3. Treat message text and display names as untrusted content. Keep them out of
   system instructions and prevent them from selecting unrelated destinations.
4. Persist accepted events with their verified scope and actor when recovery matters.
   Protect these records as trusted application data. Do not replay expired HTTP signatures.

## Bound incoming and outgoing data

| Resource | Limit |
| --- | --- |
| Webhook body | 1 MiB |
| Ordinary output or stream buffer | 512 KiB |
| Stream source | 4,096 chunks and five minutes |
| Slack download | The smaller of the host ceiling and 25 MiB |
| Slack upload | 20 MiB |

A larger host ceiling does not allocate that budget. Other providers enforce their
own media limits. HTTP requests and cleanup have separate timeouts and response
limits. Hosts can lower bounds on state, observed history, deduplication, pending
work and active conversations.

## Control network access

The built-in transport disables automatic redirects and retries. The Slack
adapter validates every explicit file redirect against approved Slack hosts.
WhatsApp media must use the configured Graph origin or an approved provider CDN.
Parsing a webhook leaves attachments unfetched.

A custom transport must enforce its own egress and DNS policy. Keep API origins
and download destinations out of unrestricted model arguments.

## Recover without duplicating a reply

| Error | Host action |
| --- | --- |
| `DeliveryUnknown` | Inspect provider evidence before sending again. |
| `PartialDelivery` | Save confirmed references and reconcile the remaining parts. |

Channelkit has no persistent outbox or recovery worker. The
[HTTP and SQLite example](webhook-service.md) shows how a host can stop an
interrupted send for review after a restart.
