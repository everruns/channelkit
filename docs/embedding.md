# Embedding in an existing host

Use `Adapter::receive` to verify and normalize a webhook, and Adapter operations for
replies/reactions/history. The host accepts work, acknowledges HTTP, authorizes actors,
executes agents, and persists any needed state/receipts. No second Channels runtime is
required. Both composition paths use the same provider implementation.

## Choose a working example

For a runnable host example independent of any Everruns internals, see
[durable HITL](hitl.md). It owns persistence and actor transitions in the example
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
a checkout path to `scripts/everruns_consumer.py`. This verifies message/actor/routing
contract compatibility for both providers. It is not a complete driver migration or
production rollout. The fixture uses no attachments; real media must first be resolved
through adapter download and host storage/authorization.
