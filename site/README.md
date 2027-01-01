# Channelkit website

Channelkit uses the same Astro, Cloudflare Nimbus, Tailwind, Pagefind and
Workers stack as [Tuika](https://github.com/everruns/tuika/tree/main/site).
The Worker serves documentation and static assets. It never receives
provider webhooks or runs an agent.

## Local build

Use a Git checkout with the repository's Rust toolchain, Python 3.11+, Node 24
and pnpm 10.34.5. Run `just site` from the repository root for a frozen install,
Worker tests, type checks, Rustdoc, examples, site generation, link and digest
verification, Nimbus checks and a Wrangler dry run. No Cloudflare login is needed.

For local development, run these commands from `site/`.

```sh
pnpm install --frozen-lockfile
pnpm dev
```

Edit Markdown in the repository. Provider guides originate in the crate docs
and are refreshed with `python3 scripts/channel_docs.py` at the root.
Register new pages in `src/lib/routes.js`. Restart dev or run `pnpm run sync:docs`
after editing a guide. The generated folders `src/content/docs/`, `.generated/`
and `dist/` are disposable. The first build downloads dependencies. Keep the
Git checkout and Cargo workspace available during builds.

Use `pnpm run build` followed by `pnpm exec wrangler dev --local` to exercise
Pagefind, redirects and Markdown negotiation in the local Worker. Astro dev
searches page titles only. Production search also indexes guide bodies.

## Cloudflare Workers

The Worker name is `channelkit`. `wrangler.jsonc` binds the generated `dist/`
directory as `ASSETS`. Only `everruns.com/channelkit` and `everruns.com/channelkit/*`
route to it on the shared domain. Keep the old custom domain
`channelkit.everruns.com` attached for permanent redirects, including deep links.
Astro builds with the public prefix and the Worker strips it for asset lookups.
Use an account that manages the active `everruns.com` zone.

To publish an approved revision from an authenticated checkout, run
`pnpm run deploy` from `site/`. The predeploy script rebuilds and checks the site.
Use Wrangler login or scoped Cloudflare credentials from the deployment
environment. No provider keys or Worker secrets are needed. Repository CI runs
the dry run only.

After deployment, confirm the home page, the chart gallery, the Rust API and
the skill download. Check HTML and Markdown separately.

```sh
curl -fsSI https://everruns.com/channelkit/getting-started/
curl -fsS -H 'Accept: text/markdown' https://everruns.com/channelkit/getting-started/
curl -fsS https://everruns.com/channelkit/.well-known/skills.json
```

## Dialogue logo

The primary mark lives in `logo.svg` at the repository root. Its interlocking
speech bubbles use Everruns navy and gold. Run `python3 scripts/readme_visuals.py`
from the root after changing the master to regenerate `logo-dark.svg`,
`logo-mono.svg` and the README cover. The favicon follows the browser color
scheme independently of the website theme. The site starts with the system
preference and remembers manual changes. The homepage channel links and guide sidebar
share provider icons in `src/components/ChannelIcon.astro`.

## Attribution

The Nimbus configuration, discovery endpoints and Worker adapt code from
Everruns' Tuika site under the MIT license in `LICENSE-tuika`. The local Inter
font for social cards is covered by `src/fonts/OFL.txt`.
