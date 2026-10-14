# Rust and provider integration

## Resolve APIs in the consuming project

Use the versions/source revisions selected by the application's `Cargo.toml` and
`Cargo.lock`. Reuse existing dependencies; when adding them, verify availability and
follow the application's dependency policy. Do not substitute a new release or source
checkout just to match an example.

Generate local documentation for the installed core and selected provider crates:

```console
cargo doc --no-deps -p channelkit -p channelkit-slack
```

Replace/add `channelkit-whatsapp` when that is an installed dependency. Rustdoc includes
each crate's `guide` module. For Markdown source, `cargo metadata --format-version 1`
lists resolved packages and their `manifest_path`; use the relevant package directory
to find `docs/getting-started.md`, `docs/slack.md`, or `docs/whatsapp.md`. These files are
bundled with the crates and do not require the upstream repository. If reading hosted
Rustdoc, select the exact resolved version and verify that its documentation exists.

Use actual `Channels`/`Adapter` methods and capabilities from those docs. Macro forms
expand to ordinary builders; compile snippets against the consuming project's versions.

## Compose with the application's runner

Pass configured adapters into the coordinator. This example assumes the host has
already resolved credentials and constructed both adapters; keep only the providers
needed by the application:

```rust
use channelkit::{Channels, MessageContext};
use channelkit_slack::Slack;
use channelkit_whatsapp::WhatsApp;

async fn reply(ctx: MessageContext) -> channelkit::Result<()> {
    ctx.thread().subscribe().await?;
    ctx.thread()
        .post(format!("echo: {}", ctx.message().text))
        .await?;
    Ok(())
}

pub fn channels(slack: Slack, whatsapp: WhatsApp) -> channelkit::Result<Channels> {
    Channels::builder()
        .adapter(slack)
        .adapter(whatsapp)
        .on_new_mention(reply)
        .on_subscribed_message(reply)
        .on_direct_message(reply)
        .build()
}
```

Replace the echo with the application's agent runner. `.data(app_data)` changes the
handler context to `MessageContext<AppData>`; register data before handlers. Use
`.on_message(...)` for a catch-all integration, or adapters directly when the host
already owns dispatch. `channels!` and `card!` are optional conveniences.

Wire existing HTTP routes to verification over the original body bytes and headers.
`Channels::receive` returns an `Ingress`; it starts no listener, handler, or durable
handoff. Apply the host's acceptance policy before returning `Ingress.response` and
dispatch accepted events explicitly. Provider authenticity does not authorize agent
tools: bind actors, installations, destinations, and control actions in the host.

## Provider configuration

Use the application's secret manager/environment or explicit adapter constructors.
`from_env` reads these variables; it does not provision accounts or install an app:

| Adapter | Required environment variables |
| --- | --- |
| Slack | `SLACK_BOT_TOKEN`, `SLACK_SIGNING_SECRET`, `SLACK_TEAM_ID` |
| WhatsApp | `WHATSAPP_ACCESS_TOKEN`, `WHATSAPP_APP_SECRET`, `WHATSAPP_PHONE_NUMBER_ID`, `WHATSAPP_VERIFY_TOKEN` |

Give each configured installation a stable host-owned identity. Keep webhook signing
secrets separate from API tokens; WhatsApp GET verification and POST signing use
different secrets. Never deserialize/reserialize a signed body before verification.

For Slack, configure the host's webhook/interactivity routes, install the app in the
intended workspace, and grant scopes for the operations actually used. Posting, history,
reactions, and media need their respective scopes. Native agent streams/controls are
conditional; consult capabilities instead of assuming every installation supports them.

For WhatsApp, use the official Business Cloud API and the intended business phone ID.
Contextual replies check the customer-service window. Approved templates are explicit
operations, never automatic fallback. Edit/delete and native history are unsupported;
streamed output is buffered. API acceptance and later delivered/read events are separate.

In both providers, preserve all confirmed receipt references on partial output. Do not
blindly retry `DeliveryUnknown` or `PartialDelivery`. Reactions/actions are feedback;
they do not themselves approve pending work or authorize cancellation.
