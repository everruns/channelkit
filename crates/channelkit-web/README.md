# Web for Channelkit

![A browser sends a question and receives streamed text over SSE.](docs/flow.svg)

Connect an authenticated browser conversation to a Rust handler. Stream responses over server-sent events using the AI SDK or AG-UI protocol.

[Integration guide](docs/web.md) · [Rust API](https://docs.rs/channelkit-web/0.1.0-alpha.8/channelkit_web/) · [crates.io](https://crates.io/crates/channelkit-web) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-web = "=0.1.0-alpha.8"
```

## Connect your HTTP handler

Implement `Authenticator` with your session and conversation checks. Implement `Sink` to route writes to the correct browser connection.

## Encode an SSE event

In your `Sink`, serialize writes to the authorized browser connection. For an AI SDK client, encode each output and send a final `[DONE]` when the response ends.

```rust
use channelkit_web::{Output, Protocol};

fn stream_event(output: &Output) -> String {
    Protocol::AiSdk.encode(output)
}
```

## Connect both ends of the stream

| Task | How it works |
| --- | --- |
| Authenticate | Derive the user ID from the session and verify ownership of the requested conversation. |
| Receive | Pass the final user message or explicit action to the adapter. Accept work in your host. |
| Stream | Encode each output with `Protocol::AiSdk` or `Protocol::AgUi` and close the response in the host. |

> Route output by both user and conversation. Your server owns backpressure, cancellation and recovery after a disconnect.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-web
```
