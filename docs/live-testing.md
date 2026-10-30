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
channel. Update the app scopes and reinstall when missing. On October 29, 2026, the
designated installation was reinstalled with reactions:read/reactions:write and
files:write, and the full reaction/media smoke passed after correcting the file API
request contracts. `--live-slack-messaging` remains a separate limited smoke test and
must not be reported as the full suite. The full command reports each operation and
cleanup separately so failures identify the stage actually reached.

The full Slack command also checks reaction add/removal and upload/download/cleanup
of its own small synthetic text file. The messaging smoke authenticates, posts Markdown, reads it back, edits it, and
removes only its own test message. Its output distinguishes the operations executed.
Provider-origin inbound webhook/button evidence must be collected by the consuming
application; locally signed fixtures are not that evidence.

WhatsApp requires the four adapter environment variables, `WHATSAPP_TEST_RECIPIENT`,
`WHATSAPP_TEST_TEMPLATE`, and `WHATSAPP_TEMPLATE_LANGUAGE`. Populate them through
Doppler's dashboard for an opted-in test recipient and approved template; do not
paste tokens into chat or logs. The designated config now contains sandbox credentials,
the `hello_world` template, and `en_US`; the refreshed token authenticated against the
test phone ID on October 29, 2026. A verified, opted-in recipient is still required,
and the sandbox token is temporary. `just live-whatsapp` fails when any prerequisite
is absent. It confirms template acceptance only; inbound, delivered/read, reactions,
buttons, and media evidence require the host's reachable webhook/recipient harness.

Never send tests to production users or an arbitrary channel. Bound test count,
media size, duration, and cost. WhatsApp messages cannot be cleaned up through this
adapter, so use synthetic non-sensitive content and a dedicated test recipient.

## Discord, Teams, GitHub, Linear and X

The additional adapters have a narrow, runnable API-acceptance smoke:

```console
just live-provider discord
just live-provider teams
just live-provider github
just live-provider linear
just live-provider x
```

Configure secrets in the consuming application's secret manager. Each run requires
`CHANNELKIT_LIVE_PROVIDER` equal to the selected provider as an explicit designated-test
opt-in, plus all variables below. Missing prerequisites fail; no external provider is
silently skipped. The existing Doppler `channelkit/dev` configuration does not imply
that all provider prerequisites have been provisioned.

| Provider | Configuration and designated destination |
| --- | --- |
| Discord | `DISCORD_APPLICATION_ID`, `DISCORD_GUILD_ID`, `DISCORD_BOT_USER_ID`, `DISCORD_BOT_TOKEN`, `DISCORD_PUBLIC_KEY`, `DISCORD_TEST_CHANNEL` |
| Teams | `TEAMS_APP_ID`, `TEAMS_TENANT_ID`, `TEAMS_SERVICE_URL`, `TEAMS_ACCESS_TOKEN`, `TEAMS_TEST_CONVERSATION` |
| GitHub | `GITHUB_REPOSITORY`, `GITHUB_TOKEN`, `GITHUB_WEBHOOK_SECRET`, `GITHUB_BOT_USERNAME`, `GITHUB_TEST_ISSUE` |
| Linear | `LINEAR_ORGANIZATION_ID`, `LINEAR_APP_USER_ID`, `LINEAR_ACCESS_TOKEN`, `LINEAR_WEBHOOK_SECRET`, `LINEAR_TEST_ISSUE` |
| X | `X_USER_ID`, `X_ACCESS_TOKEN`, `X_CONSUMER_SECRET`, `X_TEST_DM_PEER` |

The October 29, 2026 provisioning run saved dedicated GitHub and Linear credentials
and test issues; both API-acceptance smokes passed with cleanup. Discord's bot was
installed in its dedicated private test server with the approved limited permissions;
its API-acceptance smoke also passed with cleanup. A Free/F0 Teams bot and client credential were provisioned; Bot Framework
OAuth succeeded, while Teams channel activation and a designated conversation remain
pending. The host can exchange `TEAMS_CLIENT_SECRET` for a short-lived
`TEAMS_ACCESS_TOKEN`; the client secret alone does not satisfy the smoke prerequisites.
X has replacement OAuth2 access/refresh tokens, while the consumer signing secret,
verified user ID and opted-in DM peer remain pending. These observations are a dated
setup snapshot, not permission to skip preflight or a provider-origin E2E claim.

This bounded smoke posts one synthetic message and removes only its own receipt where
supported. The X DM is retained because deletion is unsupported; its configured peer
must be opted in. It reports API acceptance and cleanup separately. It does not prove
remote readback, a provider-origin inbound event, an interaction deadline, or delivery.
The Web adapter has no provider credentials; test it through the host's real browser,
session/conversation authorization, streaming connection and restart/reconnect policy.

Full release gates additionally require designated account readback and provider-origin
input for each external adapter: Discord signed commands/buttons plus Gateway messages
and reaction changes; Teams Microsoft-signed activities/card actions/reactions; GitHub
issue/review comment lifecycle; Linear comments/Agent Session prompt, stop and elicitation
continuation; X public mentions/replies, likes and private messages. Record exact-candidate
artifacts without credentials or private message content in the release evidence file.
The host must accept/persist input before acknowledging and demonstrate authorization
for any HITL continuation. Synthetic signatures never satisfy provider-origin gates.
