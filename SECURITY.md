# Security policy

[Report a vulnerability privately](https://github.com/everruns/channelkit/security/advisories/new)
or email mike@chaliy.name. Include the affected version, provider, impact and a
minimal reproduction with synthetic data. Keep credentials, signed URLs, webhook
bodies and user messages out of reports and public issues.

If you posted a credential, revoke or rotate it immediately and review its use.
Removing it from the latest commit leaves copies in history and forks. Tell the
maintainers privately where it appeared without repeating the value.

Applications must authorize actors and destinations. A verified provider webhook
proves provider provenance, not permission to execute a tool. Tokens stay in provider
adapters and never enter agent context. See [security boundaries](docs/security.md).
