# Working on Channelkit

Start with the [knowledge index](knowledge/index.md), then read the relevant
[provider contracts](knowledge/providers/index.md) and [threat model](knowledge/security/threat-model.md).
Check the working tree before editing. Preserve changes from other tasks.

## Project boundaries

- Channelkit is an embeddable Rust library. The host owns HTTP acceptance,
  authorization, agent execution, persistence, queues and restart recovery.
  Parsing a webhook never acknowledges work or starts a background worker.
- Keep database drivers, migrations, durable queues and recovery workers out of
  every library dependency subtree. Unpublished host examples may own HTTP and SQL.
- Official providers are Slack, WhatsApp, Discord, Microsoft Teams, GitHub, Linear,
  X, Web and AgentMail. Telegram and other Russian messaging channels are permanently
  excluded, including optional dependencies, examples and recommendations.
- Preserve installation and conversation scope. Report unsupported operations,
  partial receipts and unknown acceptance accurately. Never blindly retry a send.
- Keep credentials out of Git, Debug, logs, fixtures and skills. Use synthetic data
  locally. [Live tests](docs/live-testing.md) require authorized test accounts and
  destinations. Fail on missing prerequisites and report exactly what ran.

## Maintain the knowledge base

| When changing… | Update… |
| --- | --- |
| Architecture, API contracts or ownership | [Foundations](knowledge/foundations/index.md) |
| Provider behavior or limitations | [Providers](knowledge/providers/index.md) and the corresponding crate guide |
| Trust boundaries or failure cases | [Security](knowledge/security/index.md) and negative tests |
| CI, release gates, adoption or remaining work | [Operations](knowledge/operations/index.md) and the [roadmap](knowledge/operations/roadmap.md) |

Follow the [knowledge contract](knowledge/knowledge-contract.md). Give new concepts
`type` and `title` frontmatter, a cross-link and an entry in their directory's
`index.md`. Record why a decision matters and link to the source or test. Preserve
dated evidence. Distinguish proposed behavior, local fixtures, live API acceptance,
provider-origin events and deployment. Never infer live proof from a signed fixture.

## Definition of done

- [ ] Reproduce defects before fixing them. Add regression tests and cover success,
      negative cases, limits and relevant provider differences.
- [ ] Update affected READMEs, examples, user guides, changelog and migration notes.
      Keep installation versions, capability claims and examples accurate.
- [ ] Update Rustdoc on changed public APIs, including errors and safety constraints.
      Edit the Markdown embedded by `include_str!` in the crate's `docs/` directory.
      Run `python3 scripts/channel_docs.py` and include the generated channel pages.
- [ ] Update relevant knowledge, indexes, [consumer skill](skills/channelkit/SKILL.md)
      and references. Keep `crates/channelkit/skills/channelkit/` byte-identical
      to `skills/channelkit/`. Exclude maintainer-only accounts and commands.
- [ ] Run `just check` and the applicable checks below. Check the diff for secrets,
      unrelated edits and generated drift. Report any check that could not run.
- [ ] Keep each commit independently green. Verify branch CI before merging, then
      confirm required checks pass on the **exact resulting main commit**. A failing
      or pending main run leaves the work open. Fix regressions promptly and recheck.

## Checks

| Command | What it verifies |
| --- | --- |
| `just check` | Formatting, strict Clippy, workspace tests and doctests, docs, knowledge, policy, Python tests and parser probes |
| `just example` | Offline UI, threaded echo, provider tour, file approval and HTTP/SQLite restart demos |
| `just ui` | Generate the standalone browser demo in `target/channelkit-ui.html` |
| `just site` | Rustdoc with warnings denied, site links and skill artifacts |
| `just package` | Crate archives and an isolated registry-only consumer |
| `just coverage` | Production Rust line coverage of at least 95% |
| `just coverage-host` | Separate HTTP/SQLite example line coverage of at least 95% |
| `just live-slack`, `just live-whatsapp` | Designated Slack configuration via Doppler or opted-in WhatsApp recipient and approved template |

## Commits and releases

No pull requests during initial development. Use the human Git identity, small
Conventional Commits and direct merges to `main` after local checks and branch CI
pass. Never force push or bypass hooks. A push to `codex/**` or `main` can trigger
real provider operations. Review [live CI selection](docs/live-testing.md#repository-ci)
before pushing. Never tag or publish before main CI passes. Follow the
[release playbook](knowledge/operations/release.md) for exact-candidate evidence.
