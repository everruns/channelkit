# Channelkit test support

![The loopback server captures headers from a synthetic request.](docs/flow.svg)

This workspace-only crate runs a loopback HTTP server for adapter contract tests.
`Server::start` queues synthetic responses. Inspect `Server::requests` to check
the paths, headers and request bodies that the adapter sent.

> Use synthetic credentials and payloads. The server records request headers and bodies.

## Try the simulator

Run the [Slack contract tests](../channelkit-slack/README.md) to see the simulator in use.

```sh
cargo test -p channelkit-slack
```
