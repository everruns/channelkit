# GitHub for Channelkit

![A suggestion stays in the review thread for line 42.](docs/flow.svg)

Respond to issue comments, pull request discussions and inline code reviews while keeping each conversation tied to its repository.

[Integration guide](docs/github.md) · [Rust API](https://docs.rs/channelkit-github/0.1.0-alpha.7/channelkit_github/) · [crates.io](https://crates.io/crates/channelkit-github) · [Channelkit](https://github.com/everruns/channelkit)

## Install

Rust 1.95 or later · MIT · Alpha

```toml
[dependencies]
channelkit = "=0.1.0-alpha.8"
channelkit-github = "=0.1.0-alpha.7"
```

This adapter was last published at alpha.7. Its dependency range includes core alpha.8.

## Install a GitHub App

Grant issue and pull request permissions, subscribe to comment events and configure a webhook secret. Use an installation token scoped to the repository.

## Reply on the reviewed line

Keep the conversation key from the verified review comment. It carries both the pull request number and the root comment ID.

```rust
use channelkit::{Adapter, Content, Message, Receipt, Result};
use channelkit_github::GitHub;

async fn suggest_fix(app: &GitHub, review: &Message) -> Result<Receipt> {
    let target = &review.reference.conversation;
    app.post(target, Content::Markdown("Add a null check.".into())).await
}
```

## Choose the right comment API

| Task | How it works |
| --- | --- |
| Issue or PR timeline | Use `issue:NUMBER` and store receipts as `comment:ID`. |
| Review thread | Reply to `review:PR_NUMBER:ROOT_COMMENT_ID` and preserve `review:ID`. |
| Webhook intake | Verify raw request bytes with `receive` and pin the expected installation with `app_installation`. |

> Keep the original comment namespace when editing or reacting. For expiring credentials, supply a host-managed `TokenProvider`.

## Test locally

Run the contract tests from the Channelkit checkout without provider credentials.

```sh
cargo test -p channelkit-github
```
