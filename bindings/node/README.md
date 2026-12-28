# Channelkit for Node.js

![A Node.js Slack post resolves to an acceptance receipt.](../../docs/visuals/node.svg)

[![npm](https://img.shields.io/npm/v/@everruns/channelkit)](https://www.npmjs.com/package/@everruns/channelkit) [![Node.js 20+](https://img.shields.io/badge/Node.js-20%2B-339933)](https://nodejs.org/) [![MIT license](https://img.shields.io/npm/l/@everruns/channelkit)](https://www.npmjs.com/package/@everruns/channelkit)

**Slack and WhatsApp adapters, powered by Rust.** Build messaging into your application using async JavaScript, TypeScript declarations, and signed webhooks. Your application owns its server, agents, authorization, and storage.

[Slack](#send-a-slack-message) · [WhatsApp](#send-a-whatsapp-template) · [Webhooks](#receive-webhooks-and-reply) · [API](#api-at-a-glance)

## Install

```sh
npm install @everruns/channelkit
```

This is an **alpha release**. Native binaries ship inside the package; installation requires no compiler or binary downloads. See [supported platforms](#supported-platforms).

## Send a Slack message

This example posts a real message. Use a designated test channel and configure the environment variables listed below.

```js
const { Slack } = require('@everruns/channelkit');

const slack = new Slack({
  installation: 'support',
  teamId: process.env.SLACK_TEAM_ID,
  token: process.env.SLACK_BOT_TOKEN,
  signingSecret: process.env.SLACK_SIGNING_SECRET,
});

async function main() {
  const target = slack.conversation(process.env.SLACK_TEST_CHANNEL);
  const receipt = await slack.post(target, 'Hello from Channelkit!');
  console.log(receipt.status);
}

main().catch(console.error);
```

Configure these values in your application's secret manager or environment:

| Variable | Value |
| --- | --- |
| `SLACK_TEAM_ID` | Workspace ID for the installed app |
| `SLACK_BOT_TOKEN` | Bot token with scopes for the operations you use |
| `SLACK_SIGNING_SECRET` | App signing secret for webhook verification |
| `SLACK_TEST_CHANNEL` | Channel ID the bot can access |

`installation` is your application's identifier for this app installation. A receipt reports API acceptance; it does not confirm delivery or that a person read the message.

ESM consumers can use named imports:

```js
import { Slack, WhatsApp } from '@everruns/channelkit';
```

## Send a WhatsApp template

Use an approved template and an opted-in recipient for outbound conversations.

```js
const { WhatsApp } = require('@everruns/channelkit');

const whatsapp = new WhatsApp({
  installation: 'support',
  phoneNumberId: process.env.WHATSAPP_PHONE_NUMBER_ID,
  token: process.env.WHATSAPP_ACCESS_TOKEN,
  appSecret: process.env.WHATSAPP_APP_SECRET,
  verifyToken: process.env.WHATSAPP_VERIFY_TOKEN,
});

async function main() {
  const recipient = process.env.WHATSAPP_TEST_RECIPIENT;
  const target = whatsapp.conversation(recipient);
  const template = process.env.WHATSAPP_TEMPLATE_NAME;

  await whatsapp.sendTemplate(target, template, 'en_US');
}

main().catch(console.error);
```

Set the template name and language to a combination approved for your account. The library does not create templates or enroll recipients.

## Receive webhooks and reply

Pass the **original body Buffer** and request headers to `receive`. Parsing or reserializing JSON before verification changes the signed bytes.

```js
const ingress = slack.receive(rawBody, headers);
```

`receive` verifies the signature synchronously and returns normalized `events` plus a provider `response` with `status`, `content_type`, and `body` fields. Your HTTP handler sends that response. For durable processing, your host must authorize, deduplicate, and persist accepted events before acknowledging them. Parsing alone neither accepts work on the host's behalf nor starts an agent.

After the HTTP acknowledgement, a worker can reply to an accepted, authorized mention.

```js
async function replyToMention(event) {
  const message = event.kind.Message;

  if (message?.mentioned) {
    await slack.reply(message, 'I received your message.');
  }
}
```

Slack replies preserve the source conversation and its existing thread. WhatsApp replies use the verified message timestamp to check the reply window. For a WhatsApp GET verification challenge:

```js
const ingress = whatsapp.receive(Buffer.alloc(0), {}, {
  method: 'GET',
  query,
});
```

## API at a glance

Outbound operations return Promises and use Rust's async runtime without blocking Node's event loop. Unsupported provider operations fail explicitly.

| Method | Purpose |
| --- | --- |
| `conversation(channel, thread?)` | Create a scoped conversation reference |
| `receive(body, headers, options?)` | Verify and normalize an inbound request |
| `post(target, content)` | Send text or structured content |
| `reply(message, content)` | Reply using verified source context |
| `react(reference, emoji)` | Add or change a reaction where supported |
| `edit(reference, content)` | Edit a sent message where supported |
| `delete(reference)` | Delete a message where supported |
| `history(target, options?)` | Read history where supported |
| `typing(reference)` | Send a typing signal where supported |
| `sendTemplate(target, name, language, components?)` | Send a WhatsApp template |

Content helpers include `text`, `markdown`, and `card`:

```js
const { card, splitText } = require('@everruns/channelkit');

const approval = card('Approve deployment?', 'Review build 42.', [
  { id: 'approve', label: 'Approve' },
  { id: 'reject', label: 'Reject' },
]);

const chunks = splitText('A long message…', 1000);
```

`splitText` respects Unicode characters. Your host authorizes action decisions and owns any approval workflow; a card does not create a durable waiting process.

## Errors and send outcomes

`ChannelkitError` provides `code`, `details`, `retryAfterMs`, and `confirmed`.

| Outcome | Host responsibility |
| --- | --- |
| `DeliveryUnknown` | Reconcile acceptance before repeating the send |
| `PartialDelivery` | Retain confirmed references and inspect `details.source` |
| `ReplyWindowClosed` | Use an eligible, approved WhatsApp template |
| Host timeout or cancellation | Reconcile; interruption does not prove rejection |

There are no automatic retries. Errors redact credentials and raw provider bodies. Keep credentials in your application's secret manager.

## Supported platforms

Requires **Node.js 20 or later**.

| Operating system | Architecture | Minimum |
| --- | --- | --- |
| macOS | Apple Silicon or x64 | macOS 11 |
| Linux | x64 | glibc 2.35 |
| Windows | x64 | N-API compatible Node.js runtime |

Unsupported platforms fail explicitly. Linux musl and WASM are not included.

## Binding scope

This package exposes the direct **Slack and WhatsApp** adapters. Coordinator, state hooks, streaming, media, provider extensions, and other provider bindings remain Rust APIs. `providerCapabilities` describes the underlying Rust adapter; it is not a list of methods exposed by this Node binding.

Channelkit is a library. Servers, databases, recovery workers, agents, and long-running approval workflows belong to the consuming application.

## Sources of inspiration

- [Chat SDK](https://chat-sdk.dev/) and
  [BerriAI agentchat](https://github.com/BerriAI/agentchat): messaging APIs.
- [Everruns](https://github.com/everruns/everruns): agent integration use cases.
- [napi-rs](https://napi.rs/): the native Node binding.

[npm package](https://www.npmjs.com/package/@everruns/channelkit) · [Source](https://github.com/everruns/channelkit) · [MIT license](https://www.npmjs.com/package/@everruns/channelkit?activeTab=code)

## Generated UI in the source tree

Use `uiSchema(provider)`, `ui(document)`, `patchUi(document, expected, changes)`, `await adapter.planUi(document)` and `await adapter.postUi(target, document)`. The dedicated post helper defaults to `require_interactive`. The host authorizes each submitted action.
