# Durable HITL with public Channelkit APIs

An example-owned persistent actor demonstrates Slack and WhatsApp messaging,
agent work, approval, process exit, an authorized decision, and continuation.
It uses no Everruns internals and sends no live messages.

```console
cargo run -p channelkit-hitl -- demo
```

See the [complete guide](../../docs/hitl.md) for manual commands, ownership boundaries,
recovery behavior, and tests. The actor and persistence code are application examples;
they are not added to the Channelkit library or published as a workflow SDK.
