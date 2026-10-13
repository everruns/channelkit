# Security policy

Report security issues privately through GitHub private vulnerability reporting when
available, or contact mike@chaliy.name. Do not include credentials in public issues.

Applications must authorize actors and destinations. A verified provider webhook
proves provider provenance, not permission to execute a tool. Tokens stay in provider
adapters and never enter agent context. See [security boundaries](docs/security.md).
