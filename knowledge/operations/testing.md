---
type: Test Strategy
title: Verification layers
---
# Verification layers

`just check` runs format, strict lints, workspace tests/Rustdoc, docs and policy checks.
The shared loopback HTTP harness verifies real wire requests/response classifications,
not only fake method calls. Production line coverage must reach 95 percent; test-support
and executable examples are excluded because they are not published library code.
Core tests exercise routing, typed data, hooks, cancellation, scope, bounds, macros,
errors, and observed history. Provider tests exercise signed bytes and HTTP behavior.

## Offline messages and UI

`just example` checks scoped replies, duplicate suppression, a subscription,
approval recovery and all nine integrations using synthetic inputs. The
[provider CLI test](../../examples/providers/tests/cli.rs) checks two Web deltas
and the terminal frame. `just ui` builds the [browser demo](../../docs/ui.md).
The screenshot is from its host renderer. It does not establish Slack rendering,
live delivery or a deployed authorization flow.

## Recovery examples

The [HITL example](../../docs/hitl.md) adds separate-process recovery tests for both
providers, including process death after simulated acceptance, ownership release,
and refusal to repeat an interrupted send. It does not claim live-provider or
Everruns actor integration proof.

The [HTTP/SQLite host example](../../docs/webhook-service.md) adds real HTTP/SQLite
acceptance, capacity/rollback, operator authorization and separate-process crash
recovery tests. Python policy tests verify SQL is allowed only outside library
dependency subtrees. `just coverage-host` independently enforces 95 percent line
coverage for this example. The published-library coverage gate remains unchanged.
Conflict checks reuse the original signed delivery and stored normalized identity;
regenerating a wall-clock-based fixture with the same nonce can produce a different
Slack message ID after SQLite lock waits, which tests capacity instead of conflict.

## Consumer integration

The distributed [integration skill](../../skills/channelkit/SKILL.md) targets consuming
applications. Its references travel with the skill and use resolved crate guides, public
transport hooks, and host-owned tests/secret configuration. Generic build/test instructions
belong to the host project. Repository maintenance
commands, private fixtures, and designated maintainer accounts are not consumer prerequisites.

## Live provider checks

Live tests never skip missing configuration or missing scopes. A limited messaging
smoke and a complete provider suite are different evidence. Provider-origin inbound
messages require an actual reachable consuming application. The full v0.1 release
remains gated on both providers' live evidence and adopter verification.

In the upstream repository, trusted `main`/`codex/**` pushes select affected external providers for live CI.
Provider paths select that provider; shared core/test-support/dependency changes
select the external providers in the [release scope](../../release/scope.json).
Deferred providers still run offline contracts. Manual selections
remain fail-closed for every provider. Web host contracts stay in ordinary CI.
Manual dispatch verifies workflow-only changes. The protected live environment uses
a read-only single-config Doppler service token; build steps receive no provider
credentials, and executables receive only their selected entries. Missing setup fails
explicitly. Per-provider jobs serialize without cancelling active sends/cleanup and
never retry failed sends automatically. Selector/credential-isolation tests include
actual Git diffs and child processes. See [live CI setup](../../docs/live-testing.md#repository-ci)
for path rules, credential maintenance and the current Teams/X prerequisites.

### Token exchange

Teams CI obtains a fresh Bot Connector token using the existing app secret, a pinned
Microsoft login endpoint and the designated tenant UUID. The exchange refuses
redirects, bounds its response and sanitizes OAuth errors; loopback HTTP tests verify
the form bytes and failure boundaries. Only the resulting access token reaches the
test executable. The published adapter continues to accept host-owned token providers.
X CI uses an isolated OAuth-pair config with its own scoped write token; other provider
credentials remain read-only. A refresh must persist both replacement values and
confirm readback before a message can be sent. Real loopback tests cover form/Basic
auth, lost-write responses, failed persistence, scope refusal, command masking and
actual child-process credential isolation. A spending-approval flag gates paid sends.
Manual authentication-only checks are labeled separately and cannot launch messaging.

See [verification status](status.md), [threat model](../security/threat-model.md), and
[release process](release.md).

`just probe` runs a deterministic corpus of signed malformed inputs and Unicode/ID
properties in a child process with CPU/RSS/stack/wall/output controls (Linux additionally DATA/AS). It drains
output and preserves nonzero/killed exit status. This bounded corpus is not a claim
of long-running coverage-guided fuzzing or mutation testing; those remain release
requirements.

The initial alpha uses the separate evidence gate described in the [release process](release.md#initial-alpha-publication); its successful API smokes never satisfy provider-origin or deployed-adopter gates.
