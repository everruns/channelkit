---
type: Roadmap
title: Full v0.1 release requirements
---
# Full v0.1 release requirements

The Rust alpha, native bindings and offline host examples are available today.
See [current evidence](status.md) and the [channel guides](../../docs/README.md).
This page tracks work that remains for the full release. Keep the alpha scope
in [release/scope.json](../../release/scope.json) separate from these requirements.

## Complete the target features

| Area | Available today | Remaining work |
| --- | --- | --- |
| Slack intake | Signed HTTP and normalization of trusted Socket Mode envelopes | Qualify connection supervision, resume and reconnect behavior in the host. |
| Credentials | Explicit constructors and host-supplied tokens | Settle OAuth installation and refresh helpers while keeping storage in the host. |
| Agent output | Bounded streams, explicit Slack stream controls, cards and feedback | Complete stream rotation and general progress rendering. Preserve confirmed output under cancellation. |
| Actions | Builders and declarative macros | Prototype typed action IDs with compile-fail tests and parity with ordinary Rust APIs. |
| Integration | Thread subscriptions, [generated UI](../../docs/ui.md), selective email reads, Web streaming, durable approvals and HTTP/SQLite restarts | Add runnable walkthroughs for templates and receipts, feedback, streaming cancellation, media, state hooks and direct embedding. |

Keep the [design decisions](../foundations/design.md) and [ownership contract](../foundations/library.md)
intact. A proposal becomes a supported API only after implementation, tests and published guidance.

## Prove each integration on the candidate

Use authorized accounts and record the revision, scenario, sanitized artifact and
actual result. Keep manual steps explicit. Synthetic signatures and outbound
readback cannot prove that a provider delivered an inbound webhook.

| Channel | Remaining end-to-end evidence |
| --- | --- |
| Slack | Real mention and DM, subscribed follow-up, command, feedback, reactions, file round trip, history and native stream cleanup |
| WhatsApp | Challenge, recipient-origin message, contextual reply, delivered/read events, reaction changes, button/list action, template and media exchange, typing/read where provisioned |
| Discord | Signed interactions within the acknowledgement deadline, Gateway messages and remote readback |
| Teams | Licensed test tenant, designated conversation, Bot Connector activities and readback |
| GitHub | Issue and review-thread webhook lifecycle with scoped mutations and readback |
| Linear | Comment and Agent Session events, including elicitation, stop and authorized continuation |
| X | Approved cost ceiling and opted-in peer, public and private traffic with independent readback |
| Web | Deployed browser session, authorization, SSE, disconnect and recovery |
| AgentMail | Real signed inbound webhook, scoped processing and threaded reply readback |

Verify WhatsApp use against [current business terms](https://www.whatsapp.com/legal/business-solution-terms).
See [live procedures](../../docs/live-testing.md) for prerequisites, limits and cleanup.

## Qualify the adopter

Follow the [Everruns migration checklist](everruns-adoption.md). Test Slack and
WhatsApp with a deterministic runner, two endpoints for one agent, colliding IDs
across installations and two host instances. Exercise replay after restart,
partial history, authorization and interrupted output. Compare fixtures before
cutover and avoid mirrored sends. Verify the deployed revision separately from a
registry-only consumer or an optional model-backed smoke test.

## Close the release gates

- **Quality.** Retain both 95% line-coverage gates. The original changed-line
  coverage target, targeted mutation checks, extended fuzzing and sanitizer runs
  need separate evidence. Keep minimized regressions and cover signing, isolation,
  deduplication, capacity and ambiguous delivery even when coverage is green.
- **Documentation.** Verify the [Cloudflare site](site.md) under `/channelkit/` and in the root sitemap, versioned Rustdoc, example commands,
  packaged guides and skill discovery against release artifacts. Track remaining
  work on generated capability inventories, link anchors and full agent-readable
  documentation. A local site build only verifies the local artifact.
- **Compatibility.** Document breaking changes and migrations for public APIs,
  serialized identities and events. Test old values against the intended upgrade
  path. Review package versions, lockfiles, supported platforms and attribution.
- **Publication.** Follow the [release playbook](release.md). Record all full
  gates in the [evidence template](../../release/evidence.example.json) for the
  clean candidate. Confirm exact-main CI before tagging. Verify immutable registry
  checksums, consumer installs and hosted documentation after publication.

Update [verification status](status.md) with dated results and move completed
items out of this list. The release guard checks evidence fields. Maintainers
still need to review what the linked artifacts actually demonstrate.
