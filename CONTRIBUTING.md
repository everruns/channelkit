# Development and feedback

Pull requests are not accepted during initial development. Issues and feedback are
welcome. Contributions may open after an explicit maintainer decision once stable.
Maintainers use direct merges to main with Conventional Commit messages and passing
quality checks. Read [AGENTS.md](AGENTS.md) and [the knowledge](knowledge/index.md).

## Local setup

Use Git, Bash, [rustup](https://rustup.rs/), a C compiler and linker, Python 3.11+
and [just](https://just.systems/). On Linux, install the Python development
headers for the native binding. The checkout selects Rust 1.97 with rustfmt,
Clippy and LLVM tools. The [documentation site](site/README.md) also uses
Node 24 and pnpm 10.34.5. Run these commands from the repository root.

```sh
cargo install just --locked  # if missing
just example
just ui
just check
just site
just package
```

The first build and packaging may download dependencies. Tests use local
fixtures and loopback HTTP. No provider account, Doppler access or sibling
checkout is needed. Build the site in a Git checkout. Stage new guides locally
before checking the site so the builder can include them. For coverage, install `cargo-llvm-cov` with
`cargo install cargo-llvm-cov --version 0.9.1 --locked`, then run
`just coverage` and `just coverage-host`.

## Edit a channel guide

Edit the Markdown inside the provider crate. Run `python3 scripts/channel_docs.py`
to refresh the [public channel pages](docs/README.md), then run `just check` and
`just site`. See the [knowledge contract](knowledge/knowledge-contract.md) for
the full documentation workflow.

## Keeping local data private

`.env.example` lists variable names for Slack and WhatsApp. The demos do not
load a dotenv file. Keep credentials in your environment or secret manager
and store example state outside the checkout. Review staged changes for
tokens, signed URLs, message content and personal identifiers before committing.
Use [private reporting](SECURITY.md) for security issues.

[Live tests](docs/live-testing.md) require authorized accounts and explicit
test destinations. They can send messages and incur charges.
