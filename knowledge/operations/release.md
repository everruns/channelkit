---
type: Playbook
title: Release process
---
# Release process

No PR acceptance during initial development. Make clear Conventional Commits and
merge directly into main after local checks and branch CI pass. Verify main CI.
The complete `v0.1.0` target must not be tagged/published while provider-origin,
packaging or adopter gates are incomplete. No complete v0.1 release is claimed.
Registry credentials and public hosting are separate prerequisites; an internal
GitHub repository is not public documentation.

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
consumer contract validation, documentation/skill build, exact-main CI and the five
included providers' live API evidence. Copy `release/alpha-evidence.example.json`
to ignored `release/evidence.json` after the candidate commit; never fabricate passing
provider-origin, deployed-host, adopter or delivery evidence.

Publish to crates.io in listed dependency order, starting with core. Check actual
registry state before each upload, wait for the core index entry, and run `cargo publish`
with verification enabled. Never automatically retry an unknown upload outcome.
Build/test without publishing credentials; expose the scoped token only to upload.
Do not overwrite the workstation's existing Cargo credential or add a broad CI token.

After upload, verify every exact version/checksum/source SHA, download packaged guides
and skill files and compare their bytes, run a fresh registry-only consumer without
path patches (including the no-SQL boundary), and verify versioned docs.rs pages.
Publish the immutable tag and release notes with checksums and an explicit alpha label.
The source repository remains internal unless separately authorized to change visibility.
Public consumers get versioned Rustdoc/guides and the core's packaged portable skill;
standalone site deployment and full Everruns adoption remain open.
