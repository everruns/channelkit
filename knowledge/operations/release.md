---
type: Playbook
title: Release process
---
# Release process

No PR acceptance during initial development. Make clear Conventional Commits and
merge directly into main after local checks and branch CI pass. Verify main CI.
Do not tag/publish while provider live gates or packaging/adopter evidence are incomplete.
No public version has been published. Registry credentials and public hosting are
separate prerequisites; an internal GitHub repository is not public documentation.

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
