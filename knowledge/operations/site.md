---
type: Runbook
title: Channelkit documentation site
---
# Channelkit documentation site

The [site guide](https://github.com/everruns/channelkit/blob/main/site/README.md) describes the build and Cloudflare
Workers deployment for [Channelkit](https://everruns.com/channelkit/). The stack follows
[Tuika](https://github.com/everruns/tuika/tree/main/site) so both projects
can share documentation conventions while shipping independently.

The route inventory maps public guides to canonical repository Markdown.
The Python asset builder packages tracked source material, Rustdoc, real
offline examples, skill discovery and checksums. Astro renders HTML and
Markdown twins from the same guides. The Worker negotiates Markdown for
agent clients and keeps ordinary page requests on HTML. Preserve the
`Vary: Accept` header when changing caching so clients receive the right format.

Run `just site` before publishing. The CI dry run verifies Worker packaging.
Only a live check on the production path verifies DNS, TLS, routing and served
content. Record the deployed commit and compare the manifest and skill
digests with the build for that commit. Keep this evidence separate from
[package release evidence](release.md). The Worker has no provider credentials,
message handling or background work.

## Shared origin

The [Worker](https://github.com/everruns/channelkit/blob/main/site/src/worker.js) accepts the exact project path and its
descendants. The former hostname `channelkit.everruns.com` redirects with HTTP
308 so existing guide and download URLs keep working. Check the
[route tests](https://github.com/everruns/channelkit/blob/main/site/src/worker.test.js) before changing either pattern.

Both root sitemap indexes are maintained by
[everruns/landing](https://github.com/everruns/landing/blob/main/src/lib/sitemap-index.ts).
They should reference `/channelkit/sitemap.xml`, which serves the single Astro
URL set directly. The [build verifier](https://github.com/everruns/channelkit/blob/main/site/scripts/verify-site.mjs)
checks that this file contains every public guide. Revisit the mapping before
splitting the sitemap into multiple files.
