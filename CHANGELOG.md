# Changelog

## Unreleased

- Move the documentation to [everruns.com/channelkit](https://everruns.com/channelkit/)
  and redirect existing subdomain links to their matching paths.

- Redesign the homepage and guides around the Dialogue logo, with a compact
  project index, channel links, an interactive approval example, system theme
  detection and a matching favicon and README.

- Add the Channelkit documentation site with searchable guides, interactive
  examples, Markdown negotiation and [Cloudflare deployment instructions](site/README.md).
  Site builds now require Node 24 and pnpm 10.34.5 in addition to the Rust toolchain.

- Add `UiBlock::Plot` for ChartSpec v1 shared with Tuika. Web, text, SVG and
  PNG support mixed series, bands, numeric spacing, stacking and references.
  Update exhaustive Rust matches and see [migration notes](docs/charts.md#migration).

- Add typed chart blocks, checked chart updates, compact text and full tables,
  an interactive Web gallery and optional source-only SVG/PNG rendering.
  Discord now renders hosted images as embeds. Existing count meters remain
  compatible. See [migration notes](docs/charts.md#migration).

- Add generated UI documents, provider-aware JSON Schema, revisioned patches,
  typed submissions, rendering policies and Python/Node helpers. Support native
  controls on Slack, Discord, Teams and WhatsApp and opt-in Web data events.
  Update exhaustive matches for new `UiBlock` and `OutputKind` variants.
  Rebuild mismatched fallback text with `Ui::new`. Check `plan_ui` for interactive
  provider limits before migrating from text fallback.

- Add an offline generated UI preview with a custom renderer, Markdown and Slack JSON.
- Demonstrate thread subscriptions, duplicate suppression, selective AgentMail reads
  and incremental Web output. The [roadmap](knowledge/operations/roadmap.md) now lives solely in knowledge.

- Clarify published adapter versions, webhook acknowledgement order and partial
  delivery during streaming. No runtime API changes.

## 0.1.0-alpha.8 — 2026-11-29

- Add `Content::Ui`, a small channel-neutral rich message (heading, text, context,
  fields, table, divider, image, buttons) with a Markdown fallback derived from the
  same blocks. Slack draws it as native Block Kit, including tables and confirmed
  action buttons; other chat adapters use the fallback. AgentMail uses its own email types.
- Add `Slack::post_ui` and `Slack::settle_actions`, which replaces a posted message's
  buttons with a note such as who chose what.

## 0.1.0-alpha.7 — 2026-11-25

- Add the AgentMail email transport: verified incoming events, scoped
  bounded reads, plus addressing, multipart bodies and explicit send outcomes.
- Require the patched `url` 2.5.9 dependency (RUSTSEC-2026-0592).

## 0.1.0-alpha.6 — 2026-11-24

- Accept host download ceilings above the library limit instead of refusing even tiny
  files. Slack downloads use the smaller of the caller budget and a 25 MiB hard cap,
  preserving Everruns' default intake ceiling and bounded allocation/transport reads.
- Exercise the 25 MiB adopter budget against a real newly uploaded Slack file.

Published Rust alpha; all seven exact registry artifacts, packaged guides/skill,
versioned public Rustdoc and fresh registry-only/no-SQL consumption are verified.

## 0.1.0-alpha.5 — 2026-11-24

- Encode Slack user/bot lookups and thread history as bounded GET queries. Slack ignores their
  JSON parameters; hosts now receive the requested profile through native lookup
  and trusted provider calls. Query values are encoded and credentials stay headers.
- Exercise native bot-user lookup and the posted root’s thread history in the live Slack gate.

Published Rust alpha; exact registry artifacts, versioned guides/skill and fresh
registry-only consumption are independently verified.

## 0.1.0-alpha.4 — 2026-11-24

- Expose native Slack history context alongside normalized messages. Hosts retain
  subtype, file and unfurl policy while Channelkit owns paging requests and parsing;
  private download URLs remain excluded. Neutral history uses the same parser.

- Keep explicit Markdown posts within one accepted message, including formatting
  fallback, and retain a host-selected stable client message identifier.

Published Rust alpha. Exact registry artifacts, packaged guides/skill, versioned
Rustdoc and fresh registry-only consumption are verified. Everruns deployment and
provider-origin interactions remain separate qualification gates.

## 0.1.0-alpha.3 — 2026-11-24

- Discover a bot token's workspace/user through the host transport before creating
  a scoped Slack adapter. Preserve typed failures and redact credential echoes.
- Preserve retry advice for definite first-chunk stream refusals; retain partial
  markers for accepted-prefix and unknown append failures.

- Replace Slack Markdown in bounded blocks and explicitly clear old blocks during
  plain edits. Definite Markdown refusal can fall back in place without truncating
  text or dropping card actions. Qualify plain replacement through live readback.

Rust registry artifacts, packaged guides/skill, versioned Rustdoc and fresh
registry-only consumption are verified. Everruns integration and provider-origin
gates remain separate. Python/npm publication is not implied.

## 0.1.0-alpha.2 — 2026-11-24

Published Rust alpha; registry artifacts, versioned documentation and fresh
registry-only consumption are verified separately from source checks.

- Expose host-driven Slack start/append/stop streams and preserve ambiguous/partial
  acceptance without spawning a worker or automatically repeating sends.
- Support signed installation ingress before a bot token exists; outbound requests
  remain disabled. Expose original-byte signature verification for host resolution.
- Normalize signed HTTP and host-authenticated Socket Mode through one bounded,
  workspace-scoped parser; retain typed files, unfurls and private interaction context.
- Add correlation metadata, independent action values, private cards, expiring
  response handles, current status/title methods and compatibility fallback.
- Persist split receipts through an optional host observer before the next send.
  Group large Markdown into bounded native messages; preserve full plain fallback.
- Retain upload comments and file receipts. Validate media redirects against the
  existing file hosts and report sanitized HTTP status without private URLs.

This release does not complete Everruns integration or provider-origin gates.
Python and npm publication remain separate from this Rust alpha release.

- Omit absent Slack history cursor/thread arguments instead of sending JSON null,
  which Slack rejects. Exercise the public adapter history method in live CI.

- Add native Python/PyO3 and Node/N-API bindings for Slack and WhatsApp, sharing
  bounded Rust validation, authenticated ingress and delivery error contracts.
  Include type hints, standalone examples, installed-package HTTP tests, four-platform
  artifact builds and exact-main gated OIDC publication. No service or DB dependencies.

- Add a manual OIDC-only alpha publishing workflow with immutable-source, release
  evidence, exact-main quality/live checks and readback of existing versions.
  Authentication-only mode never uploads a registry version.

## 0.1.0-alpha.1 — 2026-11-02

Initial registry release candidate for `channelkit`, Slack, WhatsApp, Discord, GitHub,
Linear and Web. Teams and X remain source-only (`publish = false`). APIs may change.
Provider-origin inbound, delivered/read and deployed-adopter evidence are incomplete;
this alpha is not completion of the full v0.1 target.

- Package standalone versioned guides, registry installation instructions and a
  portable agent skill; preserve inspiration credits in public crate documentation.
- Use an explicit alpha release scope, exact-candidate evidence and live API gates.
  Automatic live CI reports the two deferred providers; manual tests still fail
  on missing prerequisites.


- Add an unpublished Axum/SQLite webhook host with durable acceptance, resumable HITL,
  operator authentication, bounded retention and separate-process crash tests.
- Enforce the no-SQL library boundary through dependency reachability while allowing
  storage owned by unpublished consuming examples.

- Add Discord, Microsoft Teams, GitHub, Linear, X, and Web adapter crates with
  authenticated input, scoped delivery, honest capabilities, and host-owned token refresh.
- Add Discord deferred replies/Gateway normalization, Teams JWT validation and reactions,
  Linear Agent Activities/HITL elicitation, and native Web streaming with SSE encoders.
- Add six packaged integration guides, a provider tour, fail-closed live smoke commands,
  provider contracts, and release evidence gates for the expanded approved provider set.

- Add in-process Channels coordination, typed data, subscriptions, routing, filters,
  bounded state/history/dispatch, and configuration/card macros.
- Add signed Slack and WhatsApp Cloud API ingress with typed provider operations.
- Add loopback HTTP end-to-end contracts and designated live-test commands.
- Add scoped feedback projection, actor-preserving controls, fenced Markdown splitting,
  native/post-edit streaming with chunk/deadline limits and partial-output receipts.
- Add canonical public guides, agent skill, library/provider-policy checks, and CI.
- Add a standalone persistent HITL actor example using public Slack/WhatsApp APIs,
  with separate-process continuation and interrupted-send recovery tests.

Full provider-origin and adopter gates remain required before tagging the complete
`v0.1.0` target. See the verification status for current evidence and limitations.
