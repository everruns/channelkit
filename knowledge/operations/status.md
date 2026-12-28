---
type: Limitations
title: Verification status
---
# Verification status

The development snapshot implements the coordinator and Slack, WhatsApp, Discord,
Teams, GitHub, Linear, X, Web, and AgentMail adapters without
service/DB infrastructure. Source and executable local tests are the evidence for
individual APIs. The [v0.1 roadmap](roadmap.md) tracks remaining implementation and release requirements.

## Current public packages

[Rust 0.1.0-alpha.8](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.8)
covers core, Slack, WhatsApp, Discord, Web and AgentMail. GitHub and Linear remain
on alpha.7. Both declare `^0.1.0-alpha.7` for core. A registry-only consumer
compiled both as `channelkit::Adapter` with core pinned to `=0.1.0-alpha.8`.
This checks type compatibility only. Teams and X are source-only. The dated entries below describe the
evidence available at each milestone.

## AgentMail email qualification: November 26, 2026

Rust `0.1.0-alpha.7` is published from immutable clean source
`c24f799115efb1939c60d849c9cfee052287dddd`, including `channelkit-agentmail`. The crate adds scoped inbox reads, signed Svix
webhooks, plus-address routing and threaded text/HTML sends. `just check` and the
workspace 95% coverage gate pass (97.92% line coverage). A live run using only the
designated testing inbox passed UTC polling, plus-address delivery, both body alternatives,
threaded reply readback, and duplicate suppression for sends and replies. Actual
provider-origin webhook delivery and deployed Everruns/real-model processing are
separate qualification steps; these runs do not establish them. All eight scoped
Rust crates passed exact registry checksum/source, packaged guide/skill, versioned
Rustdoc and isolated registry-only consumer checks. Archives, checksums and
candidate/published evidence are attached to the
[release](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.7).
The AgentMail trusted publisher is configured for the repository's `publish.yml`
and `channelkit-publish` environment; the subsequent
[OIDC publication](https://github.com/everruns/channelkit/actions/runs/45765174365)
passed. This Rust release does not claim native Python/npm publication.
See [AgentMail](../providers/agentmail.md).

## Everruns preparation: November 23, 2026

Slack now has host-driven incremental streams, typed signed/Socket Mode context,
correlation metadata, native/private cards and expiring private-response handles.
These source APIs are not a registry publication or completed Everruns migration.
See [adoption prerequisites](everruns-adoption.md).

The first branch live run failed file download with the former opaque
`media_unavailable` error; upload and both cleanup steps passed. The provider now
retains sanitized HTTP status on download failure. The subsequent dedicated
[Slack live run](https://github.com/everruns/channelkit/actions/runs/45323288100)
passed the full suite, including file byte equality and cleanup. The original
failure did not reproduce and its cause remains unconfirmed. That run tested
`0ed9e021d83783b6d7d0d7aae42f93a8c701da6e`; it is not evidence for later source,
new native agent controls or provider-origin interactions.

The next candidate's full live matrix passed WhatsApp, Discord, GitHub and Linear,
and Slack's new card/metadata acceptance, readback, edit and cleanup. Its media
failure retained `media_http_302`, establishing a redirect rather than a generic
unavailable result. Downloads now prefer the native download URL and explicitly
follow at most three redirects validated against the unchanged Slack file-host
allowlist. Regression tests reject credential-bearing, downgraded and off-host
locations before forwarding credentials and bound redirect cycles. Exact-candidate
live requalification remains required after that fix.
The next run also observed `file_deleted` at metadata lookup immediately after an
accepted upload, before downloading. The live host now uses unique filenames and
a bounded read-only availability budget for only its newly created file. This does
not assume a cause or weaken byte-equality/cleanup gates; expiry still fails, and
permission failures and sends are never retried. Tests cover settling, exhaustion
and permission refusal. Exact-candidate live results remain the deciding evidence.

Main requalification later observed `InvalidResponse` during the same download
stage; cleanup passed. Its origin remains unconfirmed. The live host's eight-read
budget also covers invalid read responses, with unchanged URL validation on every
attempt, byte-equality requirements, and fail-closed exhaustion. Closed-label
transport diagnostics report metadata/redirect host classes and read-scope presence
without printing credentials, workspace labels or private URLs. They do not widen
library credential access. Tests cover malformed reads settling and exhausting.
The diagnostic candidate's five-provider suite and an independent Slack-only run
passed; a passing run does not establish the cause of earlier failures.

## Rust alpha.6 publication: November 24, 2026

A real Everruns private-file fixture failed before download because its default
25 MiB intake ceiling exceeded Slack's former 20 MiB argument bound, even for a
tiny file. Slack now treats the argument as a ceiling and caps reads at 25 MiB.
A regression reproduced the rejection and now covers the 25 MiB host ceiling and
an unbounded host ceiling with a small response. The live gate uses the adopter's
25 MiB budget and still checks exact file bytes and cleanup. Upload limits,
validated media hosts, redirects and host egress ownership are unchanged.

Rust `0.1.0-alpha.6` is published from immutable clean source
`6a582246ac2f36e7d799d05dbea683bdab35e713` with the same seven-package scope.
Exact-main [quality/coverage/packaging](https://github.com/everruns/channelkit/actions/runs/45540526987)
and [five-provider live API](https://github.com/everruns/channelkit/actions/runs/45540526898)
passed; the exact source also passed all four native platforms. The
[OIDC publisher](https://github.com/everruns/channelkit/actions/runs/45541906604)
succeeded. All seven registry checksums/source, packaged guides/skill, versioned
Rustdoc and fresh registry-only consumption/no-SQL boundary were independently
verified. Actual archives, checksums and candidate/published evidence are attached
to the [prerelease](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.6).

This does not satisfy Everruns' provider-origin message/approval or production
adoption gates, and does not publish Python/npm packages or the stable/full target.

## Rust alpha.5 publication: November 24, 2026

Rust `0.1.0-alpha.5` is published from clean immutable source
`fb98e857c26d2d859551b750d2ca13aa9d5d9707`, with the same seven-package scope.
Slack identity and thread reads use bounded, encoded GET queries across native
helpers and trusted provider calls. The live Slack gate verifies its bot profile
and reads back its own posted root before cleanup. Installed Python/Node fixtures
exercise the native query and deterministically close retained HTTP connections.

Exact-main [quality](https://github.com/everruns/channelkit/actions/runs/45490202319),
[all five live API providers](https://github.com/everruns/channelkit/actions/runs/45490202094),
[four-platform native contracts](https://github.com/everruns/channelkit/actions/runs/45490202046)
and [OIDC publication](https://github.com/everruns/channelkit/actions/runs/45491392973)
passed. Local library line coverage was 98.33%, host-example line coverage 95.67%.
All seven exact registry checksums/source, packaged guides/skill, versioned Rustdoc
and fresh registry-only consumption with the no-SQL boundary were independently
verified. Actual registry archives, checksums and candidate/published evidence are
attached to the [prerelease](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.5).

This does not complete the separate Everruns migration, native user-origin
messages/approval clicks or deployed-host qualification, and does not publish
Python/npm packages or the stable/full v0.1 target. Teams and X remain deferred.

## Rust alpha.4 publication: November 24, 2026

Rust `0.1.0-alpha.4` is published from clean immutable source
`49577a20b701ff35ef2bb20134df2c90451553b7`, with the same seven Rust packages.
Native Slack history retains safe provider context for host subtype/file policy;
actorless system entries do not discard later messages. Explicit single-message
Markdown posts retain host metadata/client IDs without splitting or uncertain retry.

Exact-main [quality](https://github.com/everruns/channelkit/actions/runs/45470366502),
[five-provider live API](https://github.com/everruns/channelkit/actions/runs/45470366507)
and [native bindings](https://github.com/everruns/channelkit/actions/runs/45470366666)
passed. Local production coverage was 98.32%, host coverage 95.67%; examples,
probes, staged registry packaging, guides/skill and the disposable adopter contract
passed at that source. The [publisher](https://github.com/everruns/channelkit/actions/runs/45473451634)
succeeded; all seven immutable versions/checksums/source, packaged documentation and
skill, versioned public Rustdoc and a fresh registry-only consumer/no-SQL boundary
were read back successfully. The
[prerelease](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.4)
contains candidate/published evidence and archive checksums.

The Everruns server migration is being qualified separately. Native provider-origin
messages/clicks and deployed-host evidence remain open. This is not a stable/full
v0.1 claim and does not publish the Python/npm bindings.

## Rust alpha.3 publication: November 24, 2026

Rust `0.1.0-alpha.3` is published with the unchanged seven-package alpha scope.
It adds typed bot identity discovery, bounded Markdown edits that remove stale
blocks during plain retraction, replayable known-handle stream closure and typed
first-append refusal advice. The immutable source is
[`b8308a5`](https://github.com/everruns/channelkit/commit/b8308a5dcf02293ff0a6a371cd549a23be6719cf).
Exact-main [quality, coverage and packaging](https://github.com/everruns/channelkit/actions/runs/45445825714),
[five-provider live APIs](https://github.com/everruns/channelkit/actions/runs/45445825815),
[native builds](https://github.com/everruns/channelkit/actions/runs/45445825640) and
[OIDC publication](https://github.com/everruns/channelkit/actions/runs/45449355679) passed.
Registry readback verified every exact checksum/source revision, packaged guide and
skill, versioned Rustdoc and fresh registry-only consumption without SQL dependencies.
The [prerelease](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.3)
contains the candidate evidence, archive checksums, adopter contract and published
readback evidence. Local library and host-example line coverage also passed the
unchanged independent thresholds at 98.31% and 95.67% respectively.

These results qualify the Rust library primitives. Provider-origin user messages,
native approval clicks, the complete Everruns migration and native-registry
publication remain separate gates. See [Slack contracts](../providers/slack.md) and
[release process](release.md).

## Rust alpha.2 publication: November 24, 2026

Rust `0.1.0-alpha.2` is published, with the same seven-package publication
scope and Teams/X deferrals. It contains the host-driven Slack primitives, per-part
receipt callbacks, grouped Markdown and upload options required by the consuming
Everruns bridge. The immutable source is
[`0c9e7c7`](https://github.com/everruns/channelkit/commit/0c9e7c7ea3ec8a3e316f5f6f0926b369575f1906).
Exact-main [quality/packaging](https://github.com/everruns/channelkit/actions/runs/45421499977),
[five-provider live API](https://github.com/everruns/channelkit/actions/runs/45421500059),
[native builds](https://github.com/everruns/channelkit/actions/runs/45421500357), and
[OIDC publication](https://github.com/everruns/channelkit/actions/runs/45425422501) passed.
Registry readback verified all seven checksums and source revisions, packaged guides
and skill bytes, versioned Rustdoc and a fresh registry-only consumer without SQL
dependencies. The [prerelease evidence](https://github.com/everruns/channelkit/releases/tag/v0.1.0-alpha.2)
records these checks. Its verification harness now declares the echo example's URL
dependency explicitly; this tooling correction does not change the published crates.
Everruns migration and provider-origin qualification remain separate consumer work.
The separately staged npm guide release is unchanged.

## Initial alpha candidate: November 2, 2026

The maintainer requested registry publication and deferred Teams. The selected
candidate is `0.1.0-alpha.1`: core, Slack, WhatsApp, Discord, GitHub, Linear and Web.
Teams remains source-only because its free Microsoft 365 sandbox was declined again;
X remains source-only until a designated DM recipient and bounded spend approval exist.
Both manifests prohibit publication. The [alpha release process](release.md#initial-alpha-publication)
uses exact-source quality, packaging, coverage, public-doc build and live API evidence.
It does not claim completion of the separate full v0.1/provider-origin/adopter gates.
Publication and public docs.rs verification will be recorded after upload; a prepared
candidate is not yet a published artifact.

## Registry bootstrap and follow-up publication authentication

The initial alpha candidate is commit `2d2511c382f269b0d3d0e8f46b2aa82fd639d0b1`.
Its [main quality run](https://github.com/everruns/channelkit/actions/runs/41574834047)
and [five-provider live run](https://github.com/everruns/channelkit/actions/runs/41574834129)
passed. The alpha gate preserves separate full-v0.1 requirements. Registry publication
and public documentation verification are tracked independently from those CI results.
The OIDC workflow is prepared for subsequent alpha releases; registry trust records
and an actual authentication-only run must be verified before claiming it configured.
A scoped bootstrap credential is not retained as a GitHub secret.

## Live-provider evidence from October 30, 2026

The designated Slack app was reinstalled with the three missing reaction/file scopes.
The full live suite passed authentication, Markdown post/readback, edits, reaction
add/removal, file upload/download, byte equality, and file/message cleanup. Live
execution exposed file API request-contract bugs; regression tests now cover form
upload parameters, omitted absent thread timestamps, and GET metadata lookup with
encoded file IDs. The live command reports each API operation and cleanup separately.

GitHub and Linear dedicated test-issue smokes passed API acceptance and cleanup.
Discord's bot was installed in its dedicated private test server; its live smoke
passed API acceptance and cleanup. Teams has a deployed Free/F0 bot, app ID and client secret;
Bot Framework OAuth succeeded. After the approved channel-publication terms were
accepted, Azure reports the Teams Commercial channel as Healthy. CI can obtain a
fresh Connector token from the existing app secret; the real exchange verified the
designated audience, app, tenant and remaining lifetime. A Teams work/school test
account and native test conversation/service URL are still needed: the available
session is Personal. Microsoft accepted developer-program enrollment but declined
the free sandbox subscription; a licensed test tenant remains required.

WhatsApp now uses the dedicated Employee system user `Channelkit CI`, scoped to the
test app (Develop app) and Test Messaging Account (the approved, provider-required
Everything permission for sending). Meta's live token metadata confirms SYSTEM_USER,
the designated app, expiry `0` and data-access expiry `0`. Its effective scopes are
the two approved WhatsApp permissions plus Meta's baseline `public_profile` for that
system-user identity. Test-phone access and
[approved-template acceptance in CI](https://github.com/everruns/channelkit/actions/runs/41004870640)
passed with this durable credential. Delivery/read and inbound events remain unverified.

X replacement access/refresh tokens and the regenerated consumer key/secret are saved.
Verified user ID, opted-in test peer and an approved CI spending budget remain
pending. User-completed funding is confirmed, automatic recharge is disabled, and
the billing-cycle cap still needs a bounded value. No paid message test has run.
The approved isolated `channelkit/xci` config now holds
only the OAuth pair, with resolving references from `dev`. A separate 90-day
read/write token is installed in the GitHub live environment and cannot access `dev`.
The runner persists each rotated pair and confirms readback before a send; paid sends
additionally require explicit spending approval. OAuth-only verification is separate
from message acceptance and does not satisfy the provider live gate.
The [hosted authentication-only run](https://github.com/everruns/channelkit/actions/runs/41002724666)
passed Teams token acquisition and X refresh, persistence and readback without any
message/resource API calls. Its logs were checked privately for raw token/secret and
encoded client-credential disclosure; none was found.

Credentials are stored only in the designated secret manager. Generated GitHub and
Linear signing secrets and the WhatsApp verification token are not yet wired to a
public webhook receiver. No new provider-origin inbound/HITL/delivery evidence or
release is implied. Older credential observations below are historical baselines.

Change-selected live CI is configured for trusted main/development pushes, using the
`channelkit-live` GitHub environment and a read-only Doppler `channelkit/dev` service
token. The [first automatic run](https://github.com/everruns/channelkit/actions/runs/40995718982)
selected only Slack for a Slack crate-guide change and passed the full Slack suite
on a GitHub-hosted runner. The [five-provider manual run](https://github.com/everruns/channelkit/actions/runs/40995744069)
also passed Slack, WhatsApp, Discord, GitHub and Linear on that revision. WhatsApp
proved template acceptance; Discord/GitHub/Linear proved acceptance and cleanup.
Provider changes select their own suite; shared
core/dependency changes select the five alpha external providers. Teams/X deferrals
are reported explicitly; manually selecting either still fails on missing setup. Web remains in ordinary host contract CI. See the
[maintainer workflow](../../docs/live-testing.md#repository-ci) for exact routing and
credential-expiry requirements; CI setup alone is not passing live-run evidence.

## HTTP/SQLite consuming example

The unpublished `channelkit-webhook-service` example demonstrates actual signed
HTTP reception, SQLite commits before acknowledgement, a host-owned worker and
HITL continuation after process restarts. Its automated tests use a separate loopback
provider and deliberate process termination after acceptance. This is local host
integration evidence; live-provider and production/deployed-host gates stay pending.
On October 28, 2026, all 14 host integration/process tests passed locally; published
library line coverage was 98.19%, and the independent host-example coverage was
95.85%, each against its own unchanged 95% threshold. All nine crate archives and
the registry-only consumer passed, including the check that SQL is unreachable from
published library dependency roots.
See the [host guide](../../docs/webhook-service.md).

## Eight-provider expansion

On October 27, 2026, six adapter crates were added. Discord covers signed HTTP
interactions, host-authenticated Gateway normalization and REST; Teams covers pinned
Bot Connector scope and mandatory RS256/JWKS verification; GitHub covers issue and
review comments; Linear covers comments and issue-bound Agent Sessions; X covers
Account Activity webhooks and API v2 user-context output; Web uses host authentication
and a bounded output sink with AI SDK and AG-UI SSE encoders.

The expanded workspace passes 98.03% production Rust line coverage against the
unchanged 95% gate. Each new adapter individually exceeds 98% line coverage.
All six have executable contract tests. HTTP adapters exercise real loopback sockets;
Web exercises authenticated input through coordinator dispatch to encoded SSE output.
These are local integration proofs, not provider-origin E2E or live account verification.
The latest live-provider section above records subsequent credential provisioning and
partial live evidence. Full live gates remain required before the complete v0.1 release; the initial alpha
has a distinct documented scope and evidence gate. [Provider guides](../providers/index.md)
list the exact supported operations and limitations.

## Coverage and release evidence

The implementation baseline was verified on October 13, 2026. Its
[main CI run](https://github.com/everruns/channelkit/actions/runs/38355720010)
passed on Linux/macOS with Rust 1.95/1.97. Credential and permission observations below
describe the designated test setup at that time; they require rechecking before a
new live run.

The standalone HITL example adds 12 actor/process tests. With those cases, the latest
local production line coverage passed at 96.77%; the 95% gate is unchanged. Its recovery
evidence uses signed synthetic input and a simulated provider transport.

| Requirement | Evidence covered | Remaining work |
| --- | --- | --- |
| Core library and both providers | Coordinator, handlers, subscriptions, rich replies, reactions, media, and bounded streams implemented; provider differences documented | Complete the wider target features listed below |
| Local quality and integration | 55 tests/doctests; 96.55% production line coverage against a 95% gate; signed fixtures through real loopback HTTP; bounded parser/Unicode corpus | Extended fuzzing and mutation-testing evidence |
| Packaging | Real crate archives, package verification, and an isolated registry-only consumer without path patches passed | Public registry publication and verification of exact published versions |
| Slack test setup | Doppler authentication and designated bot/channel configuration; live authentication, formatted post/readback, edit, and cleanup passed | `reactions:read`, `reactions:write`, and `files:write`; full reactions/media smoke; live streaming and controls |
| WhatsApp test setup | Adapter and signed integration fixtures covered locally | Live credentials, designated opted-in recipient, and approved template; live acceptance/delivery/read, reactions, and media |
| Provider-origin E2E | Synthetic signed webhook paths tested for both providers | Actual provider-origin inbound messages and interactions; WhatsApp delivered/read events |
| Durable HITL example | Public adapter APIs with an example-owned persistent actor; 12 tests covering process restart/death, authorization, expiry, duplicate decisions, and interrupted sends | Live-provider/production-host integration remains separate |
| Everruns adoption | Disposable source consumer compiled and executed actor/message/routing mappings for both providers | Complete driver migration and candidate integration in Everruns |
| Documentation and agents | Guides, examples, Rustdoc, canonical knowledge, integration skill, discovery/digests, and local site build | Public hosting, published docs/skills digest checks, and docs.rs |
| CI and release | Baseline main CI passed; exact-revision release evidence guard implemented | A final clean candidate with every release gate passed; tag and publish afterward |

The full Slack live gate stopped at reactions with `missing_scope`, before media.
No WhatsApp live credentials were found in the inspected Doppler configs. Local
fixtures are not provider-origin proof; source consumers are not deployed-adopter
proof. At this early milestone the library had not yet been published or deployed into Everruns.

## Open target features

Socket connection supervision, OAuth install/refresh helpers, stream rotation, typed-actions derive,
general progress rendering, and a complete Everruns migration are not implemented yet.
These are open target requirements rather than shipped features. Keep current evidence
and limitations updated; never weaken a required gate to mark the target complete.

See [testing](testing.md), [Slack](../providers/slack.md), and [WhatsApp](../providers/whatsapp.md).
