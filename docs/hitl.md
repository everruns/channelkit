# Durable human-in-the-loop example

The [HITL example](../examples/hitl/README.md) demonstrates this flow with public
Channelkit APIs:

```text
verified message → persisted input → agent draft → approval card
                    process exits while waiting
verified action → persisted authorized decision → continuation → contextual reply
```

It runs with Slack and WhatsApp adapters, signed synthetic webhook fixtures, a
simulated provider transport, and a small example-owned actor. No Everruns internals,
model account, live messaging credentials, database, server, or external runtime are
required. The agent step is deterministic application logic so the example is
repeatable; substitute your runner in a real host.

For actual HTTP reception and transactional SQLite storage, see the
[HTTP/SQLite host example](webhook-service.md), which reuses this actor through an
example-owned Checkpoint interface.

## Run the complete example

From the Channelkit checkout:

```console
cargo run -p channelkit-hitl -- demo
```

Each provider's message, waiting-state inspection, decision, and continuation run in
separate child processes. The demo also attempts a conflicting duplicate decision
and another resume; it verifies there are exactly two simulated sends: one approval
card and one final reply. Checkpoint paths are printed for inspection and retained.

### Step through an approval

To pause and resume manually, choose a new directory in your trusted local workspace:

```console
cargo run -p channelkit-hitl -- start /tmp/my-hitl-demo slack
cargo run -p channelkit-hitl -- show /tmp/my-hitl-demo
cargo run -p channelkit-hitl -- decide /tmp/my-hitl-demo approve U-unapproved
cargo run -p channelkit-hitl -- decide /tmp/my-hitl-demo approve
cargo run -p channelkit-hitl -- resume /tmp/my-hitl-demo
```

Use `whatsapp` instead of `slack` for the other provider, in a separate directory.
The `decide` command generates and verifies a synthetic signed action; it does not
receive a real button click. Omitting its actor selects the demo's configured
approver. That CLI default is fixture convenience, not an authorization policy for
a deployed endpoint. `deny` exercises the rejection path without sharing the draft.

## Where the boundary lives

The [actor](../examples/hitl/src/lib.rs) receives only normalized `Event` values.
`Adapter::receive` verifies original webhook bytes. The host persists an accepted
input before it may return `Ingress.response`, then advances the actor explicitly.

The host-owned snapshot contains the original message and provider/installation/
conversation identity, prepared draft, allowed approver, deadline, approval receipt,
consumed decision, and final receipt. No adapter, token, running future, or
`MessageContext` is serialized. A fresh adapter can reply to the saved `Message`,
preserving reply context after the original handler has finished.

### Save the checkpoint

The [store](../examples/hitl/src/store.rs) takes an exclusive OS file lock, writes a
bounded checkpoint to a new file, syncs it, and atomically renames it. On Unix it also
syncs the containing directory. Waiting is persisted state: no function stays running
for the approval's lifetime. The lock ends when the command exits, including process
death. Recovery is a subsequent explicit command; Channelkit starts no recovery worker.

This is a deliberately small actor for one request in one trusted directory on one
host. Use your host's durable store, mailbox, timers, ownership/fencing, and deployment
policy for distributed applications. The example proves process restart/crash
behavior on the CI hosts, not a universal filesystem or power-loss guarantee.

## Approval and delivery semantics

The actor checks the action's provider, installation, channel/thread, source card,
opaque request-specific action ID, allowed actor, and deadline. It persists the
decision before continuing. Expired requests do not start agent work, and a duplicate
or conflicting decision cannot reopen a consumed approval. A wakeup/timer belongs
to the host; invoking `resume` also checks an awaiting request's expiry.

### Recover an interrupted send

Before either send, the actor persists `SendingApproval` or `SendingReply`. If the
process dies after the provider may have accepted output, recovery stops for
reconciliation. It never blindly retries that intent. Partial-delivery references
are preserved. The small example also stops conservatively after a rejected send;
a real host can use the typed error and provider evidence to decide safe recovery.
There is no universal exactly-once guarantee for provider side effects.

### Handle a closed reply window

WhatsApp replies retain the original source message and obey its reply-window
check. A delayed decision outside that window stays persisted as approved/denied and
returns `ReplyWindowClosed` before a new send intent is recorded. The host must choose
an explicitly approved template or obtain suitable fresh reply context; this example
does not invent that context or silently replace a reply with a template.

## Evidence

```console
cargo test -p channelkit-hitl
```

Tests cover separate-process approval/resumption for both providers, actual child
process termination after simulated provider acceptance, OS-lock release, duplicate
and conflicting decisions, denial, expiry, authorization/correlation mismatch,
tampered signatures, checkpoint bounds/schema, partial receipts, and WhatsApp's
closed reply window.

The [fixture transport](../examples/hitl/src/fixtures.rs) records only synthetic
request bodies and message IDs, never authorization headers. It performs no network
requests. Its ledger is the simulated provider's state, separate from the actor's
checkpoint; the actor does not use it to manufacture certainty during recovery.
These results are local/simulated evidence, not provider-origin E2E or production
Everruns adoption. See [live verification](live-testing.md) for those separate gates.
