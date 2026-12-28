---
type: Runbook
title: Channelkit documentation site
---
# Channelkit documentation site

The [site guide](../../site/README.md) describes the build and Cloudflare
Workers deployment for `channelkit.everruns.com`. The stack follows
[Tuika](https://github.com/everruns/tuika/tree/main/site) so both projects
can share documentation conventions while shipping independently.

The route inventory maps public guides to canonical repository Markdown.
The Python asset builder packages tracked source material, Rustdoc, real
offline examples, skill discovery and checksums. Astro renders HTML and
Markdown twins from the same guides. The Worker negotiates Markdown for
agent clients and keeps ordinary page requests on HTML. Preserve the
`Vary: Accept` header when changing caching so clients receive the right format.

Run `just site` before publishing. The CI dry run verifies Worker packaging.
Only a live check on the custom domain verifies DNS, TLS, routing and served
content. Record the deployed commit and compare the manifest and skill
digests with the build for that commit. Keep this evidence separate from
[package release evidence](release.md). The Worker has no provider credentials,
message handling or background work.
