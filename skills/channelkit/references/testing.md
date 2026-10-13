# Verification and secrets

Run `just check`, `just coverage`, and `just example`. Real loopback HTTP tests are
in both provider crates. Live prerequisites/commands are in `docs/live-testing.md`.
Doppler's scoped configuration is channelkit/dev; tokens are injected with `doppler run`.
Do not print secret values or commit environment files. Current full Slack scopes and
WhatsApp credentials are incomplete; see knowledge/operations/status.md. A limited smoke
is not the full v0.1 release gate. Adopter DB/recovery tests belong to Everruns, not this lib.
