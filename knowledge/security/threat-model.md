---
type: Threat Model
title: Messaging trust boundaries
---
# Messaging trust boundaries

| ID | Risk | Mitigation and required test |
| --- | --- | --- |
| TM-BINDING-001 | Native JSON/FFI boundary | Bound JSON/body input before Rust allocation; strict config/operation schemas; typed redacted errors; installed-wheel/tarball HTTP contracts. |
| TM-INGRESS-001 | Forged/replayed requests | Verify the provider signature or Connector token. Check signed timestamps where available and deduplicate scoped events. Test tampering, replay and size limits. |
| TM-SCOPE-001 | Cross-installation operations | Structured provider/installation keys; mismatched event and target cases. |
| TM-LOOP-001 | Self-response loops | Bot filtering and semantic message deduplication. |
| TM-MEDIA-001 | Credential-bearing arbitrary fetch | Lazy handles, approved origins, no implicit redirects, bounded streaming HTTP; Slack downloads cap the caller ceiling at 25 MiB without allocating the ceiling, and uploads retain their separate 20 MiB bound; Slack media follows at most three redirects revalidated against its unchanged file-host allowlist; private interaction responses pin the Slack hooks origin and never carry bot Authorization. |
| TM-OUTPUT-001 | Unbounded retained data/work | State/history/output/dispatch bounds and capacity failure cases. |
| TM-SEND-001 | Duplicate ambiguous sends | Typed unknown/partial results; no implicit side-effect retries; observed Slack posts stop on a failed host receipt checkpoint before another split part. |
| TM-RETRACT-001 | Stale rendered content after a plain replacement | Slack edits explicitly clear previous blocks, bound native Markdown blocks and reject lossy or multiple-message replacements. A fallback requires definite Markdown refusal and preserves the full text; card actions remain intact. The consuming host selects a bounded notice for unrepresentable retractions. Loopback tests and live readback cover block removal. |
| TM-ACTION-001 | Reaction or button treated as permission | Separate event routes; control actor retention; feedback requires a host-correlated reply; application-owned pending-action authorization. |
| TM-SECRET-001 | Token disclosure | Omit or redact credential Debug output. Sanitize API failures and scan Git for secrets. |

[Ingress trust boundaries](../../docs/security.md#authenticate-the-input) vary by
provider. Discord interactions use Ed25519, Teams uses Connector JWTs and Web
relies on host authentication. GitHub and X signatures do not establish freshness.
Host deduplication must survive restarts when replay could repeat a side effect.

Slack's trusted Socket Mode normalizer accepts only host-authenticated envelopes,
with the same workspace and body bounds as signed HTTP. It is not an unsigned HTTP
verification mode. Response URL credentials are separated from serializable display
context and neutral events; scoped expiring handles redact Debug and must be encrypted
if hosts persist them. Forged hosts, expiry and cross-installation use fail before I/O.

AgentMail verifies Svix signatures over bounded raw bytes and checks a five-minute
timestamp window before parsing. A valid signature authenticates provider delivery,
not the sender. Inbox/message/thread scope is checked on both summary and full reads;
plus tags confer no authority. The HTTPS origin is fixed, replies disable reply-all,
and unknown send outcomes are never retried internally. Contract tests cover tampering,
replay, wrong inbox/message/thread, header injection, escaped path IDs and rate limits.
The opt-in live test sends only to the designated testing inbox and its plus variants.
See [AgentMail](../providers/agentmail.md).

The shared URL dependency requires at least 2.5.9 (RUSTSEC-2026-0592), preventing
recursive origin evaluation of nested `blob:` URLs for downstream consumers too.

See [library ownership](../foundations/library.md) and [testing](../operations/testing.md).

## Generated interactions

TM-ACTION-001 applies to every generated block. Treat display text, action IDs,
links and submission values as untrusted. Bind a verified actor and message to
the correct revision before checking `Ui::submission`. Use strict delivery for
decisions. [Regression cases](../../crates/channelkit/tests/generated_ui.rs)
cover duplicate choices, stale patches and mismatched fallback text.

## Chart generation

TM-OUTPUT-001 bounds chart dimensions, dataset size and finite coordinates.
TM-MEDIA-001 keeps external URLs and font bytes host-controlled. Only locally
generated escaped SVG reaches the rasterizer. Test untrusted text, non-finite
data, oversized inputs and credential-bearing hosted URLs in the
[renderer contracts](../../crates/channelkit-charts/tests/render.rs).
