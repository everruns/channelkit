---
type: Playbook
title: Knowledge maintenance
---
# Knowledge maintenance

Knowledge records durable decisions, not copied API inventories. Update it with
behavior changes. Each concept has typed frontmatter, resolving relative links, and
at least one cross-link. Directory indexes enumerate local concepts/subdirectories.
Generated artifacts identify their producing script. `scripts/check.py` validates
links, concept metadata, package boundaries, and official provider policy.

See [library ownership](foundations/library.md) and [release process](operations/release.md).

## Updating a guide

1. Edit the canonical guide in `crates/channelkit-<provider>/docs/`. Rustdoc
   embeds the same Markdown. Use complete examples that read well on GitHub.
2. Run `python3 scripts/channel_docs.py` to refresh the nine public pages in
   `docs/`. Include the generated changes and update the [guide index](../docs/README.md)
   when navigation or release scope changes.
3. Update the relevant knowledge entry, README and consumer skill references.
   Keep the packaged skill in sync. Stage new documentation files before building
   the site because the builder excludes untracked files.
4. Run `just check` and `just site`. Verify public API changes with `just package`.

Record decisions in [foundations](foundations/index.md), open work on the
[roadmap](operations/roadmap.md) and completed checks in [verification status](operations/status.md).
Keep the original date and scope of historical evidence.

## README illustrations

Edit the diagram labels and icon paths in `scripts/readme_visuals.py` and run
`python3 scripts/readme_visuals.py`. Commit the generated SVGs with their README
changes. Keep a descriptive alt text in each README so the example still makes
sense without images. The [documentation site](../docs/README.md) includes the
tracked diagrams. Each public Rust crate also ships its own `docs/flow.svg`.
`just check` verifies the generated files and relative image links.
