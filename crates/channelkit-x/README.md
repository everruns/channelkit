# X for Channelkit

Route public mentions and replies separately from private messages. Publish replies, like posts and delete public posts.

[Integration guide](docs/x.md) · [Channelkit](https://github.com/everruns/channelkit)

> **Source only.** This adapter is available in the Channelkit checkout.
> Run the offline tests below to explore it without a live account.

## Connect an account

Use Account Activity webhooks, a numeric account ID, a user-context OAuth token and the consumer secret. Confirm endpoint access and a spending limit before live calls.

| Task | How it works |
| --- | --- |
| Public conversation | Use channel `public` and the root post ID as the thread. |
| Private conversation | Use `dm:PEER_USER_ID` with no thread. A failed DM stays private. |
| Webhook retries | Persist semantic event IDs because signed Account Activity POSTs carry no timestamp. |

> Live messaging requires approved spending and an opted-in test recipient. Group and encrypted X Chat are unsupported.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-x
```
