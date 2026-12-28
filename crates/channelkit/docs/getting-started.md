# Getting started

Channelkit coordinates messaging inside your Rust application. No database, server,
or durable worker is included. Your application supplies provider credentials, HTTP
routes, agent code, and any persistence it needs.

## Installation

The current Rust release is `0.1.0-alpha.8`, requiring Rust 1.95 or newer.
Use exact prerelease dependencies while the API is evolving:

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-slack = "=0.1.0-alpha.8"
channelkit-whatsapp = "=0.1.0-alpha.8"
```

Discord, Web and AgentMail also ship at `0.1.0-alpha.8`. Keep the same core pin
when adding `channelkit-github = "=0.1.0-alpha.7"` or `channelkit-linear = "=0.1.0-alpha.7"`.
Teams and X require a source checkout. Development uses Rust 1.97.

## Choose an integration path

- Use `Channels` to route chat events to in-process handlers.
- Call an `Adapter` directly if your application already routes events.
- Use AgentMail's typed email API for inboxes, messages and replies.

Your host manages credentials, token refresh, connection lifetimes and recovery.
See [verification status](https://github.com/everruns/channelkit/blob/main/knowledge/operations/status.md)
for the scope of the live tests.

The portable [agent skill](https://docs.rs/crate/channelkit/0.1.0-alpha.8/source/skills/channelkit/SKILL.md)
and its references are included under `skills/channelkit/` in the core crate archive.
They describe integration contracts, without maintainer commands or accounts.

## Build a card and register handlers

```rust
fn main() -> channelkit::Result<()> {
    use channelkit::{Button, card};
    let content = card! {
        title: "Choose the next step",
        body: "Summary or full report?",
        actions: [Button::new("summary", "Summary"), Button::new("report", "Full report")],
    }?;
    assert_eq!(content.actions.len(), 2);
    Ok(())
}
```

`Channels::builder().adapter(slack).adapter(whatsapp).on_message(handler).build()`
creates an in-process coordinator. It starts no listener or background service.
Register application data before handlers: `.data(app_data)` changes their context
to `MessageContext<AppData>`. `.state(host_state)` is optional; bounded memory state
is the default. `channels! { adapters: [...], data: value, on_message: handler }`
expands to the same builder and returns the same configuration errors.

```rust,compile_fail
// Unknown macro configuration is a compiler error, not an ignored option.
let _ = channelkit::card! { unexpected: "field" };
```

```rust,compile_fail
// A message handler must accept MessageContext.
async fn wrong(_: u32) -> channelkit::Result<()> { Ok(()) }
let _ = channelkit::Channels::builder().on_message(wrong);
```

## Request lifecycle

| Step | Who acts | What happens |
| --- | --- | --- |
| 1. Verify | Adapter or `Channels::receive` | Check the original request and return `Ingress` with events and a suggested response. |
| 2. Accept | Host | Deduplicate and save work according to your recovery policy. An in-memory handoff can be lost on restart. |
| 3. Acknowledge | Host | Return the provider response after acceptance. |
| 4. Dispatch | Host | Call `dispatch` to run the selected handler. |

### Select a handler

Use `.on_new_mention`, `.on_direct_message`, `.on_subscribed_message`, `.on_message`,
`.on_reaction`, `.on_action`, `.on_command`, and `.on_event` for lifecycle/control/status
events. DM handlers take priority, then subscribed threads, then mentions in unsubscribed threads, then
matching ordinary-message filters, then the default message handler. Subscription
state is checked at dispatch. Only one message handler responds by default.

Filters compose as `.and`, `.or`, or the Rust `!`/`Not` operation. A
`.before_dispatch` hook can authorize an actor after provider verification. Provider
provenance does not itself authorize tools or destinations. `.on_error` observes handler failures with the
original shared error; dispatch also returns it. Ingress, configuration, authorization,
and host state-hook errors are returned directly to the caller. A failed handler is not retried
by Channelkit. Host retries after partial side effects need host-level decisions.

## Messages, threads, and receipts

`ctx.thread().post(content).await` returns a `SentMessage`. Its receipt contains all
provider message references. Use `.like()`, `.react(emoji)`, `.edit(content)`, and
`.delete()` where supported. WhatsApp contextual replies use the original message
and check its reply window; uncontextualized sends leave the provider authoritative.

```rust
fn main() -> channelkit::Result<()> {
    use channelkit::{ConversationKey, Provider, split_text};
    let key = ConversationKey::new(
        Provider::Slack,
        "installation",
        "channel",
        Some("1.000".into()),
    )?;
    assert_eq!(key.provider, Provider::Slack);
    assert_eq!(split_text("🙂αβ", 2)?, vec!["🙂α", "β"]);
    Ok(())
}
```

### Generate a rich reply

Build `Ui` from typed blocks so the fallback follows the same data. Use
`ctx.thread().post(ui).await?` in a handler. For decisions use the direct adapter's
`post_ui_with_policy` with `UiPolicy::RequireInteractive`. Slack, Discord, Teams,
WhatsApp and opt-in Web support different controls. Fallback labels have no action.

```rust
use channelkit::{Ui, UiBlock};
fn main() -> channelkit::Result<()> {
    let ui = Ui::new(vec![
        UiBlock::Heading("Release 42".into()),
        UiBlock::Text("All three checks passed.".into()),
    ])?;
    assert_eq!(ui.fallback, "**Release 42**\n\nAll three checks passed.");
    Ok(())
}
```

[Try the custom renderer and compare outputs](https://github.com/everruns/channelkit/blob/main/docs/ui.md).

### Read history

Native history reports pagination and completeness. Observed in-process history
is bounded, omits outgoing split/stream output and can omit older content, and always reports `native = false` and
`complete = false`. It must not be described as a remote conversation archive.

### Stream and cancel output

Streams have shared byte/chunk/deadline limits, including empty chunks and stalled
sources. Control events retain optional actors; authorize stop requests using the
actor and host-owned session binding.

Cancellation is cooperative. Pass a cancellation token and await the result so
the adapter can finish cleanup.

- **WhatsApp** buffers the source before sending. A source error or cancellation
  during buffering sends nothing. Once sending begins, long text is split into
  4,096-character parts. Earlier parts can succeed even if a later part fails.
- **Slack** attempts to stop an open native stream after a source error or
  cancellation. Cleanup can fail. Both native streams and the post/edit fallback
  can leave visible output.

Save confirmed references from `PartialDelivery`. A stream reference identifies
the message without confirming every append. Reconcile `DeliveryUnknown` before
retrying any operation.

## Executable examples

From the repository root, run the offline demo with synthetic events.

```sh
cargo run --locked -p channelkit-echo -- --offline
```

The echo demo runs the same handler against both real
adapter implementations using a deterministic transport. Provider integration tests
run signed ingress through real loopback HTTP. Live commands and their prerequisites
are documented separately. See repository `docs/live-testing.md` and `docs/security.md`.

## Explicit feedback

Inside `.on_reaction` or `.on_action`, project feedback onto a host-correlated sent
reply using `event.feedback_for(&reply_reference)` (actions additionally take the
configured positive/negative wire IDs). `FeedbackEvent` retains the actor and original
reaction/action. Removed reactions and clears remain distinguishable; they are not
new positive/negative votes. No projection grants approval. Message identity checks
provider, installation, channel and message ID, even when Slack omits a root thread.

## Slack Markdown

Long Slack Markdown preserves fenced code blocks when splitting across messages,
including language hints and Unicode text. Inline Markdown still uses the provider's
renderer. Fences over 16 delimiters or 128 header bytes return a typed input error
rather than producing an invalid framed message.

## Sources of inspiration

[AgentChat](https://github.com/BerriAI/agentchat) and [Chat SDK](https://chat-sdk.dev/)
are the main API inspirations: application-owned agents, threads, subscriptions,
handlers, rich replies, reactions and streaming.
[Slack Bolt](https://github.com/slackapi/bolt-js),
[Slack Morphism](https://github.com/abdolence/slack-morphism-rust),
[Poise](https://github.com/serenity-rs/poise),
[PyWa](https://github.com/david-lev/pywa), and
[Axum](https://github.com/tokio-rs/axum) inform provider ergonomics and composition.
[Everruns](https://github.com/everruns/everruns) provides
adopter experience; its internal runtime does not define Channelkit's API.

## Generated documents

```rust
use channelkit::{Ui, UiButton, UiDocument, UiPolicy, Adapter};
fn preview(adapter: &dyn Adapter) -> channelkit::Result<()> {
    let ui = Ui::builder().heading("Build").metric("Checks", 36)
        .progress("Run tests", 75).actions([UiButton::primary("review", "Review")]).build()?;
    let _schema = UiDocument::schema_for(adapter.provider());
    adapter.plan_ui(&ui)?.check(UiPolicy::RequireInteractive)
}
```

The host verifies action IDs, URLs, actor and message ownership. Parse generated
input with `UiDocument::parse` and derive the preview with `render`. Store revisions
in the host and use `UiDocument::patch` to validate a batch before editing.

## Charts in generated UI

```rust
use channelkit::{Chart, ChartKind, Ui};
# fn main() -> channelkit::Result<()> {
let chart = Chart::new(ChartKind::Line, "Requests", ["Mon", "Tue", "Wed"])
    .series("Public", [16, 25, 21])
    .series("Private", [8, 10, 9]);
let table = chart.markdown_table()?;
let ui = Ui::builder().chart(chart).build()?;
assert!(ui.fallback.contains("Public"));
# Ok(()) }
```

Use `UiBlock::Chart` for labeled numeric series and `UiBlock::BarChart` for the
original count meter. The chart block defaults to a compact text summary on
text adapters. Use `Chart::markdown_table` to preserve all observations.
See the [chart guide](https://github.com/everruns/channelkit/blob/main/docs/charts.md).

### Portable plots

Use `ChartSpec::parse` for a bounded ChartSpec v1 string shared with Tuika.
Add the result with `Ui::builder().plot(spec).build()`. A malformed plot or
oversized fallback fails validation. The [chart guide](https://github.com/everruns/channelkit/blob/main/docs/charts.md)
covers numeric positions, mixed series, references and stacks.
