# HTTP service with SQLite and resumable approval

This is an **unpublished consuming application**, built on Channelkit's public Slack
and WhatsApp adapters. It demonstrates an actual Axum HTTP receiver, a SQLite inbox,
a host-owned worker, and approval/resumption across separate processes. Channelkit's
published packages still contain no server, SQL dependency, migrations or recovery worker.

## Run the complete local demonstration

From the source checkout:

```console
cargo run -p channelkit-webhook-service -- demo
```

No credentials, model account, external database server or Docker are required. SQLite
is bundled with this example's rusqlite dependency. The demo creates a private database
file in each printed temporary directory and retains it for inspection.

For both Slack and WhatsApp the executable starts a receiver with its worker paused,
sends a signed synthetic HTTP webhook, terminates that process, restarts it to prepare
a draft and post an approval card, terminates it while Waiting, and restarts again to
accept the authorized decision and post a reply. A separate loopback HTTP provider
remains alive across those receiver restarts. Exactly two simulated sends occur:
the approval card and the final reply. Repeated delivery does not produce another send.

The draft is deterministic example-owned logic reused from the [HITL example](hitl.md).
Replace it with the application's runner when embedding this pattern. Real agent/model
and tool side effects need their own execution/recovery contracts.

## Try it manually

Start the local receiver and its simulated provider:

```console
cargo run -p channelkit-webhook-service -- serve /tmp/channelkit-http-demo --offline
```

In another terminal:

```console
cargo run -p channelkit-webhook-service -- send-demo http://127.0.0.1:3000 slack
demo_token=synthetic-offline-operator-token-00000001
curl -H "Authorization: Bearer $demo_token" \
  http://127.0.0.1:3000/runs
```

Copy the returned run ID. Stop the server with Ctrl-C, start it again with the same
directory, and approve that saved run:

```console
cargo run -p channelkit-webhook-service -- decide-demo http://127.0.0.1:3000 RUN_ID approve
```

Use `deny` to reject instead. `send-demo` also accepts `whatsapp`. These local-only
commands mint **synthetic fixture signatures** with an intentionally public demo key;
they do not authenticate real users or work against correctly configured live secrets.
The demo control selects the stored synthetic approver; that convenience is not an
application authorization policy. Use only synthetic data in offline mode.

`SERVICE_LISTEN` changes the loopback listening address; it defaults to `127.0.0.1:3000`.
`--paused` accepts/persists HTTP input without starting a worker. Running the command
without that flag explicitly starts the host's worker. A second process cannot open
the same database directory while its first owner is alive.

## HTTP interface and storage

| Endpoint | Behavior |
| --- | --- |
| `GET /healthz` | Process liveness; does not claim worker/database readiness |
| `POST /webhooks/{provider}/{installation}` | Verify original bytes, commit the normalized events, then return the provider acknowledgement |
| `GET /webhooks/whatsapp/{installation}` | WhatsApp verification challenge; no event or acceptance is fabricated |
| `GET /status` | Operator-authenticated inbox counts by processing state |
| `GET /runs` | Operator-authenticated run IDs, phases and blocked/error indicators |
| `GET /runs/{id}` | Operator-authenticated saved snapshot, draft, decision and receipts |

Offline installations are both `hitl-demo`; configured installations are `slack` and
`whatsapp`. Unknown/unconfigured installations fail. Operator endpoints require the
Bearer token; credentials and authorization headers never enter the database.

### Commit incoming events

The [schema](../examples/webhook-service/src/schema.sql) contains `inbox` and `runs`:

- Inbox identity includes provider, installation and semantic event ID. Identical
  retries are acknowledged; the same identity with changed normalized input is rejected.
- A delivery batch commits atomically before HTTP success. SQL failure/capacity returns
  503 so a provider can retry; an identity conflict returns 409. Signature, scope and
  parsing failures are rejected before insertion. Request bodies are limited to 1 MiB.
- SQLite uses full synchronous commits, a single process owner and short synchronized
  transactions. SQLite operations run on blocking threads, away from the HTTP executor.
  No SQLite transaction is held across an external provider request.
- The worker alone changes actor state. Snapshot transitions commit before event
  completion markers; a crash between them safely replays an idempotent transition.
- A run's 24-hour approval deadline starts at **HTTP acceptance**, including when input
  waits through downtime. An expired queued request performs no agent work or send.
- Defaults retain at most 1,024 events and 128 runs; delivery batches have at most 64
  events, stored records are bounded to 64 KiB, and the database has a 16,384-page cap.
  There is no automatic pruning. Reaching capacity stops acceptance; retention and
  safe archival are a real host's responsibility.

The database directory must be private and trusted. New database/lock files use mode
0600 on Unix. Unsupported database versions and unrelated databases are refused rather
than migrated. Snapshot data includes user content; protect it as application data.

## Approval and interrupted sends

Approval requires the currently configured approver, the saved expected actor,
provider/installation, conversation, source card, opaque action ID and unexpired run.
Reactions cannot approve work. Duplicate/conflicting decisions cannot reopen a run.
The normalized decision commits before continuation, and the prepared draft/receipts
survive restarts without serializing a Rust future.

### Recover after a crash

Before output, the host commits `SendingApproval` or `SendingReply`. A process crash or
unknown/failed send leaves an inspectable blocked run; startup marks interrupted
send phases for reconciliation. It **does not automatically resend**. This deliberately
small example provides no operator repair endpoint: inspect the saved intent and real
provider evidence before implementing an authorized reconciliation procedure.

### Check the WhatsApp reply window

WhatsApp's reply window remains authoritative. If it closes after approval but before
continuation, the approved decision stays persisted and the run blocks. No template
or unrelated fresh reply context is invented. One process/one local database is the
ownership model; distributed replicas require a host with proper leases/fencing and
its own durable execution system.

## Configuring designated real accounts

For live input, configure secrets through the consuming application's secret manager:

```console
doppler run -- cargo run -p channelkit-webhook-service -- serve /private/host-state --live
```

Required host configuration:

- `CHANNELKIT_SERVICE_PROVIDERS`: explicit comma-separated `slack`, `whatsapp`, or both;
  missing configuration never silently skips a provider.
- `SERVICE_ADMIN_TOKEN`: a securely generated operator secret of at least 32 characters.
- Slack's adapter variables plus `SLACK_APPROVER_ID`.
- WhatsApp's adapter variables plus `WHATSAPP_APPROVER_ID`.

See the [Slack guide](slack.md),
[WhatsApp guide](whatsapp.md), and
[designated live-test requirements](live-testing.md) for permissions and setup.
The listener is loopback-only: the host must provide a reachable HTTPS reverse proxy,
TLS, request/connection limits, installation lookup and production authorization.
Never expose the known offline credentials or simulated provider as a live installation.
The SQL store and static per-installation approver are teaching examples, not a
production multi-tenant credential-management or agent platform.

## Verification

```console
cargo test -p channelkit-webhook-service
just coverage-host
```

Tests use real loopback HTTP and real SQLite files. They cover commit-before-ack,
transaction rollback, capacity/backpressure, identity conflicts, operator access,
wrong approvers, deadline/WhatsApp-window handling, restart continuation, graceful
shutdown, and child-process death after the simulated provider accepted both kinds
of outgoing message. Restarting never repeats those uncertain sends.

These are local integration proofs. They do not satisfy provider-origin live E2E,
a deployed-host security review, or complete Everruns adoption.
The host example has its own 95% line-coverage gate; the published-library gate
continues to measure library code separately.

Implementation references: [Axum](https://docs.rs/axum/latest/axum/),
[rusqlite](https://docs.rs/rusqlite/latest/rusqlite/), and
[SQLite commit configuration](https://www.sqlite.org/pragma.html#pragma_synchronous).
See [library ownership](../knowledge/foundations/library.md).
