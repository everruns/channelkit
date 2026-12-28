---
type: Architecture
title: Native language bindings
---
# Native language bindings

Python `channelkit` and Node `@everruns/channelkit` bind the real Rust Slack and
WhatsApp adapters through a shared bounded JSON bridge. No HTTP server, database,
agent loop, durability implementation, or runtime storage enters a library subtree.
`publish=false` on the FFI Cargo manifests prevents accidental crates.io uploads;
the dependency policy still treats all three binding crates as library roots.

## Platforms and versions

PyO3 ABI3 targets regular CPython 3.10+; napi-rs N-API targets Node 20+.
Initial binary targets: macOS 11+ arm64/x64, Windows x64, Linux x64 glibc 2.35+.
No musl or free-threaded Python guarantee. npm bundles all four native binaries,
without postinstall downloads. Python distributes four wheels. The Rust version
`0.1.0-alpha.1` maps to Python `0.1.0a1`. npm initially published
`0.1.0-alpha.1`; Node-only documentation/packaging revisions can advance its
alpha sequence independently within the same Rust base version. `0.1.0-alpha.2`
reformats the npm guide without changing the Rust adapter API. The distribution
manifest records Rust, Python and npm versions separately.

## Supported operations

The direct-adapter surface covers authenticated receive, conversations, content,
post, reply, reactions, edit/delete/history/typing where supported, and WhatsApp
explicit templates. Rust JSON models are preserved. A Slack reply posts to the
source conversation (including its existing thread); it does not invent a thread.
WhatsApp reply validates the trusted message timestamp; post leaves window policy
to Meta, mapping its rejection to ReplyWindowClosed. Hosts must authorize events
and keep trustworthy reply context. Provider capabilities describe the Rust adapter,
not completeness of the foreign API. Coordinator, durable hooks, streaming, media,
provider extensions and the other seven providers remain Rust-only.

## Verification

Both FFI libraries are thin envelope/async glue and tested by importing actual
installed packages. Shared bridge behavior remains in the Rust coverage gate.
Language tests use real loopback HTTP, synthetic tokens and signatures, including
unknown and partial acceptance. CI runs these for every supported binary platform;
changes under bindings also select Slack and WhatsApp external API gates. No
synthetic request is described as provider-origin proof.

See [Python](../../bindings/python/README.md), [Node](../../bindings/node/README.md),
[library ownership](library.md), and [release process](../operations/release.md).
