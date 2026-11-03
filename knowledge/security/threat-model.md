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
| TM-MEDIA-001 | Credential-bearing arbitrary fetch | Lazy handles, approved origins, no redirects, bounded streaming HTTP. |
| TM-OUTPUT-001 | Unbounded retained data/work | State/history/output/dispatch bounds and capacity failure cases. |
| TM-SEND-001 | Duplicate ambiguous sends | Typed unknown/partial results; no implicit side-effect retries. |
| TM-ACTION-001 | Reaction or button treated as permission | Separate event routes; control actor retention; feedback requires a host-correlated reply; application-owned pending-action authorization. |
| TM-SECRET-001 | Token disclosure | No credential Debug implementation; sanitized API failures; secrets absent in git. |

See [library ownership](../foundations/library.md) and [testing](../operations/testing.md).
