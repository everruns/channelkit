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

Expect one approval card and one final reply per provider. Look for `Accepted`
on the first decision and `AlreadyResolved` when a second user action attempts
to reverse it. The demo checks the number of sends in `provider.jsonl`.

## Try a rejected approval

Use a fresh directory to see what changes when a signed click comes from the
wrong actor. Run the commands from the repository root.

```sh
state="$(mktemp -d)/approval"
cargo run --locked -p channelkit-hitl -- start "$state" slack
cargo run --locked -p channelkit-hitl -- decide "$state" approve U-unapproved
cargo run --locked -p channelkit-hitl -- show "$state"
cargo run --locked -p channelkit-hitl -- decide "$state" deny
cargo run --locked -p channelkit-hitl -- resume "$state"
```

The first click prints `Ignored` and the actor remains `Waiting`. Omitting the
actor selects the authorized fixture user. The final reply reports the denial
and keeps the draft private.

See the [complete guide](../../docs/hitl.md) for manual commands, ownership boundaries,
recovery behavior, and tests. The actor and persistence code are application examples;
they are not added to the Channelkit library or published as a workflow SDK.
