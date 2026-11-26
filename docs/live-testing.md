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

The Slack command verifies the authenticated bot through native user lookup before
posting and reads its posted root through native thread history, so request encoding
regressions cannot hide behind JSON-only fixtures.
The full Slack command also checks reaction add/removal and upload/download/cleanup
of its own small synthetic text file. The messaging smoke authenticates, posts Markdown, reads it back, edits it, and
removes only its own test message. Its output distinguishes the operations executed.
Provider-origin inbound webhook/button evidence must be collected by the consuming
application; locally signed fixtures are not that evidence.

The full Slack host uses a unique filename and gives its just-created file a bounded
eight-read availability budget for `file_deleted`/`file_not_found` metadata responses
and invalid read responses. The latter includes malformed metadata and rejected URL
shapes; each attempt still applies the complete URL/redirect validation.
It reports every pending read, keeps the same file ID, and still requires byte equality
and cleanup. Upload, completion, message sends and permission errors are never retried.
This consumer-only read policy does not add automatic retries to the library.

WhatsApp requires the four adapter environment variables, `WHATSAPP_TEST_RECIPIENT`,
`WHATSAPP_TEST_TEMPLATE`, and `WHATSAPP_TEMPLATE_LANGUAGE`. Populate them through
Doppler's dashboard for an opted-in test recipient and approved template; do not
paste tokens into chat or logs. The designated config now contains sandbox credentials,
the `hello_world` template, `en_US`, and the verified opted-in test recipient. On
October 29, 2026, the live command confirmed template API acceptance. The designated
config now uses the Employee system user `Channelkit CI`, assigned only the test app
(Develop app) and Test Messaging Account (the provider-required Everything permission
for sending). Meta verified `SYSTEM_USER`, the designated app, token expiry `0` and
data-access expiry `0`. The two selected WhatsApp scopes are
`whatsapp_business_management` and `whatsapp_business_messaging`; Meta additionally
includes its baseline `public_profile` scope for the system-user identity. The
[durable-token CI run](https://github.com/everruns/channelkit/actions/runs/41004870640)
passed approved-template API acceptance. The credential remains revocable.
`just live-whatsapp` fails when any prerequisite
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
| Teams | `TEAMS_APP_ID`, `TEAMS_TENANT_ID`, `TEAMS_SERVICE_URL`, `TEAMS_TEST_CONVERSATION`; CI uses `TEAMS_CLIENT_SECRET` to obtain a fresh token, or accepts an explicitly supplied `TEAMS_ACCESS_TOKEN` |
| GitHub | `GITHUB_REPOSITORY`, `GITHUB_TOKEN`, `GITHUB_WEBHOOK_SECRET`, `GITHUB_BOT_USERNAME`, `GITHUB_TEST_ISSUE` |
| Linear | `LINEAR_ORGANIZATION_ID`, `LINEAR_APP_USER_ID`, `LINEAR_ACCESS_TOKEN`, `LINEAR_WEBHOOK_SECRET`, `LINEAR_TEST_ISSUE` |
| X | Direct example: `X_USER_ID`, `X_ACCESS_TOKEN`, `X_CONSUMER_SECRET`, `X_TEST_DM_PEER`. CI additionally requires `X_CLIENT_ID`, `X_CLIENT_SECRET`, its isolated rotation store, and `X_LIVE_SPENDING_APPROVED=true` after budget approval |

The October 29, 2026 provisioning run saved dedicated GitHub and Linear credentials
and test issues; both API-acceptance smokes passed with cleanup. Discord's bot was
installed in its dedicated private test server with the approved limited permissions;
its API-acceptance smoke also passed with cleanup. A Free/F0 Teams bot and client
credential were provisioned; Bot Framework OAuth succeeded and Azure reports the
Teams Commercial channel as Healthy. A Microsoft 365 work/school test account and
designated native conversation remain pending; a Personal Teams account does not
satisfy Microsoft's app-development prerequisites. The CI runner exchanges `TEAMS_CLIENT_SECRET` for a short-lived
`TEAMS_ACCESS_TOKEN` at Microsoft's tenant-specific token endpoint, requesting only
the Bot Connector scope. It masks the fresh token and passes it to the executable;
the client secret stays in the runner. Local direct example invocations still need
`TEAMS_ACCESS_TOKEN`. The client secret alone does not supply the designated
conversation or activate the Teams channel. Microsoft accepted developer-program
enrollment but declined this account's free sandbox eligibility; a licensed work/school
test tenant is still needed before a native test conversation can be captured.
X has replacement OAuth2 access/refresh tokens and its regenerated consumer key/secret
saved in Doppler, while verified user ID and opted-in DM peer remain pending. These observations are a dated
setup snapshot, not permission to skip preflight or a provider-origin E2E claim.

X funding is confirmed and automatic recharge is disabled. Set an explicit approved
spending cap and opted-in recipient before enabling paid live calls; never enable
automatic top-ups without authorization. X OAuth2 access tokens expire after two hours and
refresh tokens rotate on use. The CI runner refreshes once and confirms atomic
secret-manager persistence before sending. Only `X_ACCESS_TOKEN` and `X_REFRESH_TOKEN`
are populated in the dedicated `channelkit/xci` Doppler config. The `dev` config
references them as `${xci.X_ACCESS_TOKEN}` and `${xci.X_REFRESH_TOKEN}`. The live
GitHub environment holds `DOPPLER_X_ROTATION_TOKEN`, scoped read/write to `xci` only
with a 90-day lifetime; this token cannot access `dev`. Rotate it before expiry.
The runner reads the latest pair inside the serialized X job, refreshes with the
existing confidential client and verifies both persisted replacements before launching
the executable. A lost persistence response triggers readback, not a repeated refresh
or write. An unconfirmed rotation stops before sending; inspect the store and reconnect
the grant if necessary. Fresh tokens are masked; refresh/store credentials never reach
the executable. Do not run local X refresh concurrently with CI. Missing scope, store
credentials or spending approval fails explicitly. See [X pricing](https://docs.x.com/x-api/getting-started/pricing) and
[X token lifetimes/rotation](https://docs.x.com/fundamentals/authentication/oauth-2-0/oauth-1-0a-token-exchange).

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

## Repository CI

The [live workflow](../.github/workflows/live.yml) runs on trusted pushes to `main`
and `codex/**`. Its selector compares the complete push range, including deleted and
renamed paths; a new branch compares against its merge base with `origin/main`.

| Changed path | External live tests selected |
| --- | --- |
| `crates/channelkit-<provider>/**` | That external provider if in the alpha publication scope; otherwise an explicit source-only deferral |
| `crates/channelkit/**`, `crates/channelkit-test-support/**`, root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | All six alpha external providers |
| `examples/echo/**` | Slack and WhatsApp |
| `examples/providers/**` | Discord, GitHub, Linear and AgentMail; Teams/X reported source-only |
| Other paths, including Web | No external send; ordinary CI still runs all contracts |

The Web adapter has no hosted provider account. Its authenticated host/SSE contracts
run in ordinary CI; this does not claim public browser E2E. Changes confined to the
top-level documentation, knowledge or CI plumbing do not send messages automatically.
Provider crate guides follow their crate's path rule. Verify workflow changes with a manual
dispatch, choosing `all` or a comma-separated list of supported external providers:

```console
gh workflow run live.yml --ref main -f providers=slack,whatsapp,discord,github,linear
```

For Teams/X credential maintenance, manual dispatch also supports `auth_only=true`.
This exchanges OAuth credentials (and persists X's rotated pair) without starting
the messaging executable or calling any message/resource API. Jobs and summaries
are explicitly labeled authentication-only; a pass is not message acceptance,
delivery, inbound webhook proof or a completed provider live suite.

```console
gh workflow run live.yml --ref main -f providers=teams,x -f auth_only=true
```

Each selected provider is a separate job with an explicit prerequisite check. Missing
credentials, destinations, scopes, expired credentials and cleanup failures fail that
job; there are no silent skips or automatic send retries. Automatic push selection
uses `release/scope.json`: Teams and X are source-only, explicitly reported in step
summaries, and retain offline contract coverage. Manually selecting either still fails
until its setup is complete. Manual `all` includes them and is not a passing alpha
scope shortcut. Adding a provider to the release scope requires complete live setup.
Step summaries identify selected tests and pass/fail; logs report the API operations
actually reached. These jobs do not satisfy provider-origin inbound/delivery gates.

The GitHub environment `channelkit-live` permits only `main` and `codex/*` branch
deployments. Its `DOPPLER_TOKEN` secret is a read-only service token for the single
`channelkit/dev` config, initially provisioned with a 90-day lifetime. Rotate it in
that environment before expiry. Provider credentials remain in Doppler; do not copy
them into repository files or GitHub secrets. Only trusted repository writers may
push those branches or dispatch runs; fork PRs receive no live-test credentials.

The pinned official Doppler action masks outputs and disables global environment
injection. Jobs build before fetching secrets. The runner passes only the selected
provider's required entries to the executable and excludes Doppler authentication
and other providers' credentials. Jobs serialize per provider across refs and do not
cancel a running send/cleanup when a new commit arrives. A timeout or interrupted
runner may leave acceptance/cleanup unknown: inspect the designated account before
manually rerunning; never blindly retry a send. Keep test scopes/destinations narrow
and maintain credential expiry in Doppler. These are maintainer CI requirements,
not requirements for applications consuming the library.

## AgentMail designated inbox

The alpha.7 live gate requires `AGENTMAIL_API_KEY` and `AGENTMAIL_TEST_INBOX`
in the scoped Channelkit test configuration. The runner permits only
`everruns-testing@agentmail.to`, with plus aliases created by the test. It compiles
the opt-in test before fetching credentials, then runs its executable once with
only the selected provider's secrets. Polling, plus delivery, text/HTML, threaded
replies and send/reply idempotency are checked. This is API delivery evidence;
provider-origin signed webhook qualification remains a separate full-release gate.
