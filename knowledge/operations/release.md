---
type: Playbook
title: Release process
---
# Release process

No PR acceptance during initial development. Make clear Conventional Commits and
merge directly into main after local checks and branch CI pass. Verify main CI.
The complete `v0.1.0` target must not be tagged/published while provider-origin,
packaging or adopter gates are incomplete. No complete v0.1 release is claimed.
Public source availability does not establish registry publication or a deployed docs site.

Package libraries with canonical crate-contained guides. In a temporary staged
registry, check sibling dependency resolution and a consumer with no workspace/path
patches. Verify exact published versions, docs.rs, docs/skills digests, and adopter
consumption before claiming a release complete. Do not reuse mutable tags or retry
already-published version uploads blindly.

See [testing](testing.md), [verification status](status.md), and
[knowledge contract](../knowledge-contract.md).

On October 13, 2026 the official crates.io API returned 404 for `channelkit`,
`channelkit-slack`, and `channelkit-whatsapp`. This is availability evidence, not a
reservation. Recheck names/ownership before the first publish.

## Prepare candidate evidence

After the final candidate commit, copy `release/evidence.example.json` to the ignored
`release/evidence.json`, fill its exact revision and sanitized artifact pointers, and
run `just release-check`. Evidence remains outside the candidate tree to avoid a
self-referential commit hash. The guard also requires a clean source working tree;
changing source invalidates earlier evidence. Missing evidence is a failing gate.

## Initial alpha publication

On November 2, 2026 the maintainer requested registry publication with Teams deferred.
The initial candidate is `0.1.0-alpha.1`: core, Slack, WhatsApp, Discord, GitHub,
Linear and Web. `release/scope.json` records the complete inclusion/deferral inventory.
Teams and X use `publish = false`; Teams needs a licensed test tenant, and X needs an
opted-in recipient and approved spending cap. Both remain in local/CI contract tests.
Automatic live CI selects only the alpha's external providers and reports each deferral;
explicit manual selections retain the original fail-closed prerequisites.

This is a separate prerelease channel, not an exemption marking the full v0.1 gate
complete. `just release-check` still requires every original full-target gate.
`just release-check-alpha` additionally requires a `0.1.0-alpha.N` version, matching
Cargo publication flags, exact recorded scope, clean source equal to `origin/main`,
quality, both 95% coverage gates, examples/probes, staged registry-only consumption,
consumer contract validation, documentation/skill build, exact-main CI and all scoped
external providers' live API evidence. Copy `release/alpha-evidence.example.json`
to ignored `release/evidence.json` after the candidate commit; never fabricate passing
provider-origin, deployed-host, adopter or delivery evidence.

### Upload and verify the alpha

Publish to crates.io in listed dependency order, starting with core. Check actual
registry state before each upload, wait for the core index entry, and run `cargo publish`
with verification enabled. Never automatically retry an unknown upload outcome.
Build/test without publishing credentials; expose the scoped token only to upload.
Do not overwrite the workstation's existing Cargo credential or add a broad CI token.

After upload, verify every exact version/checksum/source SHA, download packaged guides
and skill files and compare their bytes, run a fresh registry-only consumer without
path patches (including the no-SQL boundary), and verify versioned docs.rs pages.
Publish the immutable tag and release notes with checksums and an explicit alpha label.
The source repository and repository-hosted guides are public.
Public consumers get versioned Rustdoc/guides and the core's packaged portable skill;
standalone site deployment and full Everruns adoption remain open.

## OIDC after bootstrap

The maintainer authorized AgentMail publication in alpha.7. It is included in
`release/scope.json`, archive/registry-consumer checks, and the exact-candidate
`live_agentmail` gate. The new crate requires first-publication bootstrap credentials. The full v0.1 gate also requires its provider-origin
webhook proof; synthetic signatures and polling readback do not satisfy that gate.

crates.io requires an API token for a crate's first publication. After the seven
initial packages exist, bind each crate's GitHub trusted publisher to owner
`everruns`, repository `channelkit`, workflow `publish.yml`, environment
`channelkit-publish`. The GitHub environment permits only deployments from `main`.
No long-lived registry token or fallback is stored in GitHub. The official pinned
`rust-lang/crates-io-auth-action` exchanges GitHub OIDC for a short-lived token and
revokes it in its post step. Creating the registry trust records requires explicit
confirmation because they grant persistent publishing authority.

The workflow is manual and defaults to authentication-only. It validates the alpha
tag/version, ancestry from main, the `candidate-evidence.json` release asset, latest
exact-source main quality run and each expected live API job before authentication.
Branch runs, authentication-only provider jobs and an empty live selection cannot
substitute for those proofs. Publication uses an isolated checkout of the immutable
tag; tooling comes from the trusted main workflow revision. Package verification
runs before registry-token injection, and ordinary Cargo verification remains enabled
for uploads. Existing versions are downloaded and checked against the source SHA,
checksum and packaged docs/skills before being skipped; upload errors stop the job.
The workflow cannot publish stable/full-target versions through the alpha policy.

### Check registry authentication

Attach the ignored exact-candidate evidence as `candidate-evidence.json` when preparing
the corresponding GitHub prerelease. Verify OIDC without uploading another version:

```console
gh workflow run publish.yml --ref main -f tag=v0.1.0-alpha.1 -f auth_only=true
```

For a later fully validated alpha candidate, dispatch with `auth_only=false`.
Afterwards run `scripts/verify_published.py` from the exact released source checkout;
OIDC exchange success alone is not evidence of publication or documentation readiness.
See [crates.io trusted publishing](https://crates.io/docs/trusted-publishing).

## Python and Node native packages

`bindings.yml` builds four native platforms and tests installed wheels on CPython
3.10 and 3.14 and installed tarballs on Node 20 and 24. The assembly job requires
all four ABI3 wheels and all four N-API binaries, verifies package inventory, and
records SHA-256 digests plus the exact source revision in `manifest.json`.
There is no source-only placeholder or install-time downloader.

### Promote native packages

Dispatch `publish-bindings.yml` from main with that main push's successful Native
bindings run ID. It requires exact-source green quality and Slack/WhatsApp live
API jobs, validates every downloaded byte, then publishes using the corresponding
`channelkit-pypi` or `channelkit-npm` environment. Both environments permit main
only. PyPI pending OIDC can bootstrap the project but does not reserve its name
until upload. npm's unscoped name is owned by an unrelated project; our package
is `@everruns/channelkit`. Initial npm staging uses an authenticated maintainer;
subsequent staged uploads use the configured trusted publisher. Promotion requires
npm's human release approval/2FA. No long-lived registry secret belongs in CI.

npm updates its rendered README only with a new package version. For a Node-only
guide revision, advance the npm alpha sequence while keeping the Rust base version;
do not republish an existing Rust/Python version. The native build still verifies
all four platforms from the exact main revision. Select `npm_tag=latest` when the
approved stage should become the default install, or retain the default `alpha`
tag for an opt-in release. The tag is chosen before staging; it requires no broader
OIDC permissions. Verify the actual npm page, its code-block layout, packaged README,
registry archive hash and fresh default installation after human promotion.

Publication is complete only after registry metadata, archive hashes, ownership,
and installation from each registry have been verified. A pending publisher or
staged upload is not a published usable version. See [native ownership](../foundations/bindings.md).
