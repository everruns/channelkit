# Embedding in an existing host

Choose `Channels` for in-process handlers. If your host already routes chat events,
use the provider’s `Adapter` directly. AgentMail has a separate typed email API.

1. Resolve the installation from trusted configuration. Use the matching adapter
   to verify the request and normalize the events.
2. Authorize the actor and destination. Deduplicate each event in its installation
   and save accepted work before acknowledging the webhook.
3. Return the suggested provider response, including challenges with no work.
4. Run the handler or worker. Save receipts and [reconcile uncertain sends](security.md#recover-without-duplicating-a-reply)
   before retrying.

## Choose a working example

Try [human approval across restarts](hitl.md). It owns persistence and actor transitions in the example
application and uses only public Channelkit interfaces.

The [HTTP/SQLite host example](webhook-service.md) additionally demonstrates actual
webhook serving, transactional acceptance and a host-owned worker across process restarts.
Its SQL and HTTP dependencies belong only to the unpublished consuming application.

## Integrate with Everruns

Everruns already owns installation lookup, encrypted credentials, channel bindings,
turn delivery, cancellation/approval authorization, and durable recovery. Keep those
ownership boundaries. Map Message/Reaction/Control values into Everruns' contracts in
the adopter; never add Everruns dependencies to Channelkit. The adapter can consume
an injected Transport implemented over the host's egress boundary.

Before switching live delivery, compare normalization/rendering through fixtures and
run a disposable adopter test. Never mirror outbound side effects into two providers.
The repository's adopter consumer check is kept separate from package dependencies.

### Check contract compatibility

`just adopter` compiles and executes `examples/everruns-bridge/main.rs` against a local
Everruns contracts checkout without modifying it. Set `EVERRUNS_SOURCE_ROOT` or pass
a checkout path to `scripts/everruns_consumer.py`. Use a Rust toolchain supported
by both workspaces. For example, Everruns contracts 0.55.0 requires Rust 1.100.

```sh
RUSTUP_TOOLCHAIN=1.100.0 EVERRUNS_SOURCE_ROOT=../everruns just adopter
```

This verifies message/actor/routing
contract compatibility for Slack and WhatsApp. It is not a complete driver migration or
production rollout. The fixture uses no attachments; real media must first be resolved
through adapter download and host storage/authorization.
