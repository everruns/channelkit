# Webhook service example

![The HTTP host commits a verified event to SQLite before acknowledging it.](../../docs/visuals/webhook-service.svg)

An unpublished HTTP/SQLite host consuming the public Channelkit Slack/WhatsApp APIs.
It reuses the standalone HITL actor and owns its own inbox, checkpoints, worker,
authorization and server. No SQL dependency enters the published libraries.

## Run the demo

```sh
cargo run -p channelkit-webhook-service -- demo
```

## What to look for

Follow the checkpoint paths printed by the demo.

1. The receiver commits the signed input before returning HTTP success.
2. The worker prepares a draft and posts an approval card.
3. After another restart, an authorized decision releases the saved reply.

## Inspect the result

Open either printed `host.sqlite` file in a SQLite client. Run these read-only
queries after the demo exits.

```sql
SELECT provider, status, count(*) FROM inbox GROUP BY provider, status;
SELECT provider, phase, blocked FROM runs;
```

For the Slack database you should see the following rows.

```text
slack | processed | 2
slack | Complete  | 0
```

The message and decision account for both inbox rows. The duplicate decision
received another HTTP 200 without creating a third row. The completed run has
no pending recovery block. The WhatsApp database shows the same counts.

The demo uses real loopback HTTP, real SQLite and separate receiver processes. All
credentials/signatures/provider responses are synthetic. The [full guide](../../docs/webhook-service.md)
covers manual operation, schema, restart/crash behavior, limits and live configuration.
