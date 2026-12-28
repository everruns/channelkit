# Pause and resume a human approval

![A saved draft survives restart and an authorized decision allows a reply.](../../docs/visuals/hitl.svg)

An example-owned persistent actor demonstrates Slack and WhatsApp messaging,
agent work, approval, process exit, an authorized decision, and continuation.
It uses no Everruns internals and sends no live messages.

## Run the demo

```sh
cargo run -p channelkit-hitl -- demo
```

## What to look for

| Phase | What survives the restart |
| --- | --- |
| Draft | The proposed reply and the expected approver |
| Decision | The authorized choice and its source card |
| Resume | The final receipt prevents a second reply |

Expect one approval card and one final reply per provider.

See the [complete guide](../../docs/hitl.md) for manual commands, ownership boundaries,
recovery behavior, and tests. The actor and persistence code are application examples;
they are not added to the Channelkit library or published as a workflow SDK.
