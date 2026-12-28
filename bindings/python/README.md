# Channelkit for Python

![Awaiting a Slack post in Python returns an acceptance receipt.](../../docs/visuals/python.svg)

Native Python bindings to Channelkit's Rust Slack and WhatsApp adapters. A library
for application-owned agents: no server, database, agent runtime, or background worker.

[Slack](#send-a-slack-message) · [WhatsApp](#reply-on-whatsapp) · [Webhooks](#signed-webhooks-and-replies) · [Platforms](#supported-platforms)

## Install

```sh
python -m pip install 'channelkit==0.1.0a1'
```

## Send a Slack message

Use a designated test channel and provide the workspace ID, bot token and signing secret through your host environment. This example posts a real message.

```python
import asyncio
import os
from channelkit import Slack, text

slack = Slack("support", os.environ["SLACK_TEAM_ID"],
              os.environ["SLACK_BOT_TOKEN"], os.environ["SLACK_SIGNING_SECRET"])

async def main():
    receipt = await slack.post(slack.conversation(os.environ["SLACK_TEST_CHANNEL"]),
                               text("Hello from Rust-backed Python!"))
    print(receipt["status"])  # accepted, not delivery confirmation

asyncio.run(main())
```

## Signed webhooks and replies

Pass the **original request bytes**, headers, method and query to `receive`.
The returned `events` use the Rust JSON model (`event["kind"]["Message"]`,
`Action`, `Reaction`, etc.). Verification is synchronous; outbound methods are
async and release the GIL. Only your host decides when to accept the HTTP request,
store/deduplicate events, authorize actions, and start agent work.

Keep the HTTP response independent of outbound calls. In this example,
`accept_once` is a host function that authorizes, deduplicates and stores work.
Return the response status, content type and body through your HTTP framework.

```python
async def handle_webhook(raw_body, request_headers, accept_once):
    ingress = slack.receive(raw_body, request_headers)
    for event in ingress["events"]:
        await accept_once(event)
    return ingress["response"]
```

After acknowledgement, have your worker process each accepted event.

```python
async def reply_to_mention(event):
    message = event["kind"].get("Message")
    if message and message["mentioned"]:
        await slack.reply(message, "I received your message")
```

## Reply on WhatsApp

`WhatsApp(installation, phone_number_id, token, app_secret, verify_token)`
verifies Meta signatures and GET verification challenges. `reply(message, text)`
uses the verified message's timestamp for WhatsApp's customer-service window.
`post` leaves window enforcement to Meta; a provider window rejection is
reported as `ReplyWindowClosed`. For outbound conversations, use `await whatsapp.send_template(target, "approved_template", "en_US")` with
an approved template and an opted-in recipient. No templates or recipients are
created automatically.

## API and failure contracts

Both adapters expose `conversation`, `receive`, `post`, `reply`, `react`, `edit`,
`delete`, `history`, and `typing`; WhatsApp also exposes `send_template`.
Provider-specific unsupported operations fail explicitly. Helpers `text`,
`markdown`, `card(title, body, [{"id": "approve", "label": "Approve"}])`,
`conversation`, and Unicode-aware `split_text` are validated by Rust.
Type hints ship with the package.

### Handle uncertain sends

Catch `ChannelkitError` and inspect `code`, `details`, `retry_after_ms`, and
`confirmed`. `DeliveryUnknown` must **never** be blindly retried.
`PartialDelivery` includes confirmed message references and `details["source"]`.
No automatic retries occur. A cancelled task or host timeout is also not proof
that a send was rejected; retain pending work and reconcile before recovery. Provider bodies and credentials are redacted from
errors. Keep credentials in your host's secret manager; never log request headers.

`provider_capabilities` describes the underlying Rust provider. This initial
binding does **not** expose the coordinator, state hooks, streaming, media,
Slack-specific extensions, or other provider adapters. Use Rust for those APIs.
The host owns long-running approvals, persistence, recovery, and authorization.

## Supported platforms

CPython 3.10+ (regular GIL builds): macOS 11+ arm64/x64, Windows x64, and
Linux x64 glibc 2.35+. No musl, free-threaded Python, or other-platform claim.

## Sources of inspiration

Channelkit draws on [Chat SDK](https://chat-sdk.dev/),
[BerriAI agentchat](https://github.com/BerriAI/agentchat), and
[Everruns](https://github.com/everruns/everruns).
The native bridge uses [PyO3](https://pyo3.rs/) and
[pyo3-async-runtimes](https://github.com/PyO3/pyo3-async-runtimes).

[Project](https://github.com/everruns/channelkit) ·
[MIT license](LICENSE)

## Generated UI in the source tree

Use `ui_schema(provider)`, `ui(document)`, `patch_ui(document, expected, changes)`, `await adapter.plan_ui(document)` and `await adapter.post_ui(target, document)`. The dedicated post helper defaults to `require_interactive`. The host authorizes each submitted action.
