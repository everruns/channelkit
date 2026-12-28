# Webhook service example

An unpublished HTTP/SQLite host consuming the public Channelkit Slack/WhatsApp APIs.
It reuses the standalone HITL actor and owns its own inbox, checkpoints, worker,
authorization and server. No SQL dependency enters the published libraries.

## Run the demo

```sh
cargo run -p channelkit-webhook-service -- demo
```

## What to look for

Follow the printed checkpoint paths as the receiver restarts, loads the saved approval and completes the reply.

The demo uses real loopback HTTP, real SQLite and separate receiver processes. All
credentials/signatures/provider responses are synthetic. The [full guide](../../docs/webhook-service.md)
covers manual operation, schema, restart/crash behavior, limits and live configuration.
