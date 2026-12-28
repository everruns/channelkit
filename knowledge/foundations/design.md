---
type: Architecture
title: Public API decisions
---
# Public API decisions

Channelkit uses async Rust and Tokio. An application can run a deterministic echo
handler without an LLM SDK, a hosted service or an Everruns checkout. The v0.1
target makes no WASM or `no_std` compatibility promise.

## Choose where routing lives

| Host need | Interface | Responsibility |
| --- | --- | --- |
| Subscribe to a thread and route later messages | `Channels::builder()` | Register handlers, accept events, then explicitly dispatch them. |
| Bring an existing dispatcher, such as Everruns | Provider adapter | Call the same provider operations directly. Keep ordering, deduplication and recovery in the host. |
| Preserve email recipients, MIME alternatives and threads | `AgentMail` | Use the typed email client. The chat handler abstraction would lose envelope semantics. |

The [library contract](library.md) defines dispatch order. Use `.data(...)` for
application services and `.state(...)` for narrow coordination hooks. The default
memory state is bounded and transient. Neither mode moves session, storage or
authorization policy into the library.

## Keep provider differences visible

- Scope identities by provider and installation before looking up conversations,
  message references, credentials or deduplication keys. Reject unknown providers.
  A custom transport changes HTTP policy without introducing a provider ID.
- Use ordinary builders for the full API. `channels!` and `card!` share their
  validation and error behavior. Keep provider-specific features in typed extensions.
- Prefer explicit unsupported results over silently dropping buttons or changing
  destinations. Slack can stream in eligible DM threads. WhatsApp buffers text,
  enforces reply windows and requires an explicit template outside the window.
- Keep API acceptance, delivery and read status distinct. Retain confirmed
  references across split sends. The host reconciles ambiguous outcomes.
- Treat reactions and actions as input. Authorization requires an authenticated
  actor, a scoped destination and a valid host-owned pending operation.

See [provider contracts](../providers/index.md) and [security boundaries](../security/threat-model.md).

## Design sources

The [AgentChat model](https://github.com/BerriAI/agentchat/blob/fb892cb8945af17b2e6dbe7aa1563daeb15cfcad/docs/architecture.md)
informed the single-handler path. [Chat SDK](https://github.com/vercel/chat/blob/1e7a61e69edfe8a922fe4064eb2b6fccac3d06ca/packages/chat/src/types.ts)
informed threads, subscriptions and receipts. [Bashkit](https://github.com/everruns/bashkit/blob/272054df93eaa783b131009ae22e36076acfeb7a/knowledge/operations/documentation.md)
informed indexed knowledge and packaged guides. [Everruns adoption](../operations/everruns-adoption.md)
tests the direct adapter boundary. See the [original comparison](https://github.com/everruns/channelkit/blob/aa62fc3dace4ef3c103d6b3cff1009d9516a8afd/PLAN.md)
for research provenance and the [README](../../README.md#sources-of-inspiration) for attribution.
