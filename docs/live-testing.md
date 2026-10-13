# Live tests and Doppler setup

The Channelkit checkout is configured for Doppler project `channelkit`, config `dev`.
Login is scoped to the checkout. `SLACK_BOT_TOKEN`, `SLACK_SIGNING_SECRET`, and
`SLACK_TEST_CHANNEL` reference designated existing test secrets through Doppler.
`SLACK_TEAM_ID` is verified from Slack auth metadata. Secret values are not committed.

```console
doppler login --scope "$PWD" --no-copy
doppler setup --project channelkit --config dev
just live-slack
```

Full Slack testing requires chat:write, the appropriate history scopes,
reactions:read/reactions:write, files:read/files:write, and membership in the designated
channel. Update the app scopes and reinstall when missing. The current reused test
installation lacks reactions:write and files:write; the full reaction/media gate is
not satisfied. `--live-slack-messaging` is a separate limited smoke test and must not
be reported as the full suite.

The full Slack command also checks reaction add/removal and upload/download/cleanup
of its own small synthetic text file. The messaging smoke authenticates, posts Markdown, reads it back, edits it, and
removes only its own test message. Its output distinguishes the operations executed.
Provider-origin inbound webhook/button evidence must be collected by the consuming
application; locally signed fixtures are not that evidence.

WhatsApp requires the four adapter environment variables, `WHATSAPP_TEST_RECIPIENT`,
`WHATSAPP_TEST_TEMPLATE`, and `WHATSAPP_TEMPLATE_LANGUAGE`. Populate them through
Doppler's dashboard for an opted-in test recipient and approved template; do not
paste tokens into chat or logs. No matching WhatsApp credentials were present in the
checked development/test configs. `just live-whatsapp` fails when any prerequisite
is absent. It confirms template acceptance only; inbound, delivered/read, reactions,
buttons, and media evidence require the host's reachable webhook/recipient harness.

Never send tests to production users or an arbitrary channel. Bound test count,
media size, duration, and cost. WhatsApp messages cannot be cleaned up through this
adapter, so use synthetic non-sensitive content and a dedicated test recipient.
