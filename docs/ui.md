# Generated UI and custom renderers

See [Charts](charts.md) for classic charts and portable plots, static exports and
interactive dashboard.

Turn structured agent output into a message that people can read and act on.
A single Rust `Ui` can produce native controls, a structured Web event or a
Markdown preview. The APIs below for documents, planning and updates are in
the source tree and have not shipped in alpha.8.

[Run the example](#try-the-release-review) · [Build the message](../examples/echo/examples/ui.rs) · [Read the browser renderer](../examples/echo/examples/ui.html) · [Handle decisions](#handle-a-decision)

## Try the release review

From the repository root, run `just ui` and open `target/channelkit-ui.html`.
The documentation site also links directly to **Interactive release review**.
To build the same file with Cargo alone, run the following commands.

```sh
mkdir -p target
cargo run --locked -p channelkit-echo --example ui -- --html > target/channelkit-ui.html
```

![Custom renderer with three release checks, durations and Approve and Hold controls](visuals/release-ui.png)

Choose **Approve** and cancel the confirmation. Try **Hold** to replace both buttons
with a decision, then **Reset**. Switch to **Slack JSON** to inspect the adapter’s
payload, including the confirmation text. The demo runs entirely in your browser.
It makes no requests and stores no decisions.

### What a reader without buttons sees

The **Markdown** tab shows the exact `Ui::fallback` string. Here is how GitHub
renders it. Formatting varies by client.

> **Release 42**
>
> All three checks passed. Ready for staging?
>
> **Service:** Checkout · **Target:** Staging
>
> | Check | Result | Duration |
> | --- | --- | ---: |
> | Unit tests | Passed | 24 s |
> | Integration tests | Passed | 1 min 12 s |
> | UI snapshots | Passed | 8 s |
>
> _Build #1842 · 3 checks · 1 min 44 s_
>
> **Approve** · **Hold**

The last line contains labels only. For a real decision, provide a route to an
authenticated review page or use a supported native interaction. Never treat
someone typing “Approve” as proof of permission.

## Choose a message type

| Task | Use |
| --- | --- |
| Stream a running explanation | Text chunks through the adapter’s streaming API |
| Offer a short set of choices | `Card` with buttons on a channel that supports them, such as [WhatsApp](whatsapp.md) |
| Present a report with fields, a table and actions | `Ui::new` and `Content::Ui` |
| Render application controls in a browser | Keep `ui.blocks` in the host and send them over your authenticated application protocol |
| Send email | [AgentMail](agentmail.md) with explicit text and optional HTML bodies |

## From agent output to a message

Give the model a narrow data schema. For example, accept a list of check names,
results and durations. Have the host verify release identity and compute the
summary from trusted build data. Keep destinations, action IDs, approval policy
and URLs under application control.

```rust
use channelkit::{Result, Ui, UiBlock, UiField};

fn summary(passed: u32, total: u32) -> Result<Ui> {
    if passed > total || total == 0 {
        return Err(channelkit::Error::InvalidInput("check counts"));
    }
    Ui::new(vec![
        UiBlock::Heading("Release checks".into()),
        UiBlock::Fields(vec![UiField {
            label: "Passed".into(),
            value: format!("{passed} of {total}"),
        }]),
    ])
}
```

Use `ctx.thread().post(summary(3, 3)?).await?` inside a message handler.
The [full example](../examples/echo/examples/ui.rs) adds a table, context and buttons.

- Build with `Ui::new(blocks)` after every change. Validation rejects a supplied
  fallback that disagrees with the blocks.
- Bound input before building the message. Core allows 100 blocks, 10 fields per
  group, 25 buttons per row and 100 data rows by 20 columns per table. Button IDs
  must be unique across the message. The fallback has a 512 KiB ceiling.
- Treat Markdown, mentions, links and images as untrusted. Check URL destinations
  against your own policy. HTTPS alone does not establish trust.

## Plan a generated interaction

Run `just ui-playground` and open `target/channelkit-playground.html` for an
offline deployment form. The [input document](../crates/channelkit-web/examples/deployment.json)
and [DOM renderer](../crates/channelkit-web/src/ui.mjs) show the two sides of
the contract. The renderer treats Markdown as text and requires an explicit
URL allowlist callback before creating links or loading images.

Use `UiDocument::schema()` for the full JSON Schema or
`UiDocument::schema_for(provider)` to narrow the model's choices. The Web
schema assumes structured output. Pass at most 512 KiB to `UiDocument::parse`.
The runtime also checks bounds, uniqueness and cross-field rules. Validate the
result against a host-owned list of allowed actions, labels, links and mentions.
Never let a generated confirmation choose the operation it authorizes.

```json
{"version":"1","blocks":[
  {"id":"title","block":{"heading":"Review deployment"}},
  {"id":"choice","block":{"select":{"id":"target","label":"Environment",
    "options":[{"id":"dev","label":"Development"},{"id":"stage","label":"Staging"}]}}}
]}
```

Each node ID addresses a patch. Each control ID identifies a submitted action.
Keep input and option IDs unique across the message. Use 1–100 ASCII letters,
digits, hyphens or underscores for node, input, select and option IDs.
Use `UiBlock::Steps` and `Progress` for public status, `Metric` and `Badge` for
summaries, and `List`, `Callout`, `Code` and `Quote` for supporting detail. `BarChart` accepts up to
32 labeled counts. `Details` expands inline on text destinations. Use
`Ui::builder().approval(question, approve_id, reject_id)` for a two-button decision.

```rust
use channelkit::{Adapter, ConversationKey, Receipt, Result, UiDocument, UiPolicy};

async fn deliver(adapter: &dyn Adapter, target: &ConversationKey, input: &str) -> Result<Receipt> {
    let ui = UiDocument::parse(input)?.render()?;
    let plan = adapter.plan_ui(&ui)?;
    plan.check(UiPolicy::RequireInteractive)?;
    adapter.post_ui_with_policy(target, ui, UiPolicy::RequireInteractive).await
}
```

Planning makes no network calls. Inspect `plan.blocks` in source order.
Unsupported combinations may return an error during planning. `BestEffort`
allows the adapter's normal fallback. `RequireInteractive` protects controls,
`RequireNative` requires every block to be native, and `TextOnly` explicitly
sends the fallback as text. Plans describe local rendering. Delivery can still
fail due to remote limits, permissions or a closed reply window.

| Destination | Interactive output | Limits to plan for |
| --- | --- | --- |
| Slack | Buttons with values and confirmations, single and multiple selects | Forms require a different surface. Strict interaction sends refuse Markdown fallback. |
| Discord | Embed with button rows and selects | Five rows, five buttons per row or one select with up to 25 options |
| Teams | Adaptive Card buttons and one form or choice set | One input group per card |
| WhatsApp | Reply buttons or one list | Three buttons or ten choices, 1,024 character interactive body |
| Web with `with_ui()` | Structured UI with forms and selects | Requires a compatible host sink and client |
| Default Web, X, GitHub, Linear | Text fallback | Action labels cannot be clicked |

Discord, Teams and WhatsApp reject interactive buttons carrying independent
values or confirmations. Keep sensitive state behind an opaque action ID.
AgentMail uses its own message types.

## Update a snapshot

Apply `doc.patch(expected_revision, changes)` to a host-owned document.
Append, replace and remove operate on node IDs. A failed batch leaves the
snapshot unchanged. A successful batch returns freshly validated UI and
increments the revision once. Compare revisions in host storage, serialize
writes, and use `Adapter::edit` where supported or `Web::update_ui` with the
original message reference. Reconcile ambiguous sends before trying again.

After verifying a reply and correlating it to the correct snapshot, call
`ui.submission(&event)` for a checked button ID, choice values or form map.
Forms support text, finite numbers, dates, times and checkboxes. Required
checkboxes must be checked. Recheck application rules and access at execution.

## Render for each destination

**Slack.** Call `channelkit_slack::ui_payloads(&ui)?` to inspect the payloads
without sending. Slack allows 50 blocks and one native table with up to 99 data
rows plus its header. Additional tables become Markdown. A message that cannot
fit the native layout can fall back to Markdown before sending. A definite
`invalid_blocks` response can also trigger fallback. Keep the returned receipts
and [reconcile uncertain sends](security.md#recover-without-duplicating-a-reply).

**Web.** The [Web adapter](web.md) defaults to text. Opt into structured SSE
with `Web::with_ui()`. Add the authenticated conversation, message ID and a
unique event ID to client submissions before routing them to the adapter.
The screenshot above shows a custom host rendering the structured blocks.
The [renderer](../examples/echo/examples/ui.html) builds DOM nodes with `textContent`
and supports the subset used by the report. For a production renderer, validate
block types, render unsupported content as safe text, authorize the connection and
bind every action to the current user and conversation.

## Handle a decision

1. Save the pending operation, allowed actor, expiry and destination before posting.
   Correlate the receipt with the pending operation.
2. Verify the incoming interaction and match its actor, installation, conversation,
   message and action ID. A confirmation dialog only captures intent.
3. Persist one authorized decision atomically. Reject stale or duplicate actions.
4. On Slack, `settle_actions` reads the message back, removes all action rows and
   appends a context note. If that update fails, keep the decision and reconcile
   the display separately.

Try the [restartable approval demo](hitl.md) to see an authorized decision survive
a process exit and a conflicting second click.
