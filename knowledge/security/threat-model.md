---
type: Threat Model
title: Messaging trust boundaries
---
# Messaging trust boundaries

| ID | Risk | Mitigation and required test |
| --- | --- | --- |
| TM-BINDING-001 | Native JSON/FFI boundary | Bound JSON/body input before Rust allocation; strict config/operation schemas; typed redacted errors; installed-wheel/tarball HTTP contracts. |
| TM-INGRESS-001 | Forged/replayed requests | Raw-byte HMAC; timestamp checks; missing/invalid/tampered/bounded-body cases. |
| TM-SCOPE-001 | Cross-installation operations | Structured provider/installation keys; mismatched event and target cases. |
| TM-LOOP-001 | Self-response loops | Bot filtering and semantic message deduplication. |
| TM-MEDIA-001 | Credential-bearing arbitrary fetch | Lazy handles, approved origins, no implicit redirects, bounded streaming HTTP; Slack downloads cap the caller ceiling at 25 MiB without allocating the ceiling, and uploads retain their separate 20 MiB bound; Slack media follows at most three redirects revalidated against its unchanged file-host allowlist; private interaction responses pin the Slack hooks origin and never carry bot Authorization. |
| TM-OUTPUT-001 | Unbounded retained data/work | State/history/output/dispatch bounds and capacity failure cases. |
| TM-SEND-001 | Duplicate ambiguous sends | Typed unknown/partial results; no implicit side-effect retries; observed Slack posts stop on a failed host receipt checkpoint before another split part. |
| TM-RETRACT-001 | Stale rendered content after a plain replacement | Slack edits explicitly clear previous blocks, bound native Markdown blocks and reject lossy or multiple-message replacements. A fallback requires definite Markdown refusal and preserves the full text; card actions remain intact. The consuming host selects a bounded notice for unrepresentable retractions. Loopback tests and live readback cover block removal. |
| TM-ACTION-001 | Reaction or button treated as permission | Separate event routes; control actor retention; feedback requires a host-correlated reply; application-owned pending-action authorization. |
| TM-SECRET-001 | Token disclosure | No credential Debug implementation; sanitized API failures; secrets absent in git. |

Slack's trusted Socket Mode normalizer accepts only host-authenticated envelopes,
with the same workspace and body bounds as signed HTTP. It is not an unsigned HTTP
verification mode. Response URL credentials are separated from serializable display
context and neutral events; scoped expiring handles redact Debug and must be encrypted
if hosts persist them. Forged hosts, expiry and cross-installation use fail before I/O.

See [library ownership](../foundations/library.md) and [testing](../operations/testing.md).
