# Channelkit contributor guidance

Channelkit is a library, not a service. Published library packages contain no DB, SQL
driver, migrations, durable queue or recovery worker. The host owns servers,
authorization, persistence and agents. Unpublished consuming examples may own HTTP
and SQL dependencies; these must never enter a library dependency subtree.
Official providers are Slack, WhatsApp, Discord, Microsoft Teams, GitHub, Linear, X,
Web, and AgentMail. Telegram and other Russian messaging
channels are permanently excluded, including optional dependencies and examples.

## Workflow

No pull requests during initial development. Work in small increments and merge
directly to main with Conventional Commits after local checks and branch CI pass.
Use the human Git identity. Never force push or bypass hooks. Main CI must pass
before any release. Existing files may belong to another active task; preserve them.

## Commands

- `just check`: format, strict clippy, tests, documentation/policy checks
- `just coverage`: production Rust line coverage, minimum 95 percent
- `just coverage-host`: independent HTTP/SQLite host example line coverage, minimum 95 percent
- `just example`: offline echo, provider tour, file HITL and HTTP/SQLite restart demos
- `just live-slack`: designated Slack test config via Doppler; no silent skips
- `just live-whatsapp`: explicit opted-in recipient and approved template
- `just package`: packaging and published-consumer readiness

Read `knowledge/index.md` and relevant provider/security knowledge before changing
behavior. Update tests, guides, and knowledge with the implementation. Errors and
capabilities must be honest. Never retry a send with unknown acceptance blindly.
Webhook parsing never acknowledges host acceptance or launches a background worker.
Keep credential values out of Debug, logs, fixtures, skills, and git. Live tests
use only designated accounts/conversations, fail on missing prerequisites, and report
which operations actually ran. Do not claim provider-origin webhook proof from a
synthetic signed request. See `docs/live-testing.md` and `knowledge/operations/release.md`.
