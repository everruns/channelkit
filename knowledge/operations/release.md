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
