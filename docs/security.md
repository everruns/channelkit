# Security boundaries

Provider HMAC verification proves provenance, not application authorization. The
host authorizes actors, pending approvals, tool actions, and target conversations.
Channelkit keys every operation by provider and installation. Unknown providers are
rejected. Tokens remain in adapters and credential-owning hosts, outside model input.

Webhook bodies are bounded at 1 MiB. Output/stream buffers are bounded at 512 KiB. Streams accept at most 4096 chunks
and five minutes of source time; HTTP operations and cleanup can add their bounded
request duration.
Slack downloads read at most the smaller of the host ceiling and 25 MiB; Slack
uploads retain their separate 20 MiB cap. Larger host ceilings do not allocate that
budget. Other adapters retain their declared media bounds. HTTP operations also
have timeout/response-size limits.
State entries, local history, deduplication, pending work, and active conversations
are bounded. Applications may configure lower limits and provide narrower hooks.

The built-in HTTP transport follows no redirects and performs no implicit retries.
Slack media URLs must be on approved Slack file hosts. WhatsApp media URLs must be
on the configured Graph origin or approved provider CDN hosts. A caller-supplied
transport owns its actual egress/DNS policy. Never expose API-origin configuration
or arbitrary downloads as unscoped model arguments. Attachment references are lazy;
webhook parsing does not fetch files.

Retries of an ambiguous send can duplicate a visible reply. DeliveryUnknown and
PartialDelivery are deliberate outcomes. The library has no persistent outbox,
exactly-once claim, hidden worker, or restart guarantee. Hosts retaining normalized
accepted events must treat those records as trusted application data and preserve
scope/actor provenance without reusing expired HTTP signatures.

Feedback reactions are not approval grants. Cards/actions carry opaque identifiers;
the host verifies requester identity, action expiry, pending state, and replay policy.
Provider text/display names are untrusted conversation data. Do not turn them into
system instructions or resolve unrelated channels merely because an event names them.
