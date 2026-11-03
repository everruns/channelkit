# channelkit-whatsapp

[![MIT](https://img.shields.io/badge/license-MIT-3c9c51)](https://opensource.org/license/mit)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-dc6b35)](https://www.rust-lang.org/)

Async Rust messaging for application-owned agents. Channelkit is a library with no
service, database, migrations, or durable worker. Your application owns HTTP,
authorization, agents, persistence, and recovery.

Initial alpha release candidate. APIs may change; provider-origin inbound and
delivery verification remains incomplete.

```toml
[dependencies]
channelkit-whatsapp = "=0.1.0-alpha.1"
```

[Versioned API and guide](https://docs.rs/channelkit-whatsapp/0.1.0-alpha.1/channelkit_whatsapp/)
· [Packaged guide](docs/whatsapp.md)

Use the adapter directly or register it with `channelkit::Channels`. Parsing input
does not acknowledge HTTP or start work. Preserve `DeliveryUnknown` and partial
receipts; never blindly retry a send with unknown acceptance.
