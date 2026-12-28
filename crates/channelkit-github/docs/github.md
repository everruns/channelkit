# GitHub conversations

GitHub issues and pull requests are conversations. Issue/PR timeline comments and PR
review comments use different APIs and identities; both are supported explicitly.

> **Published version.** Use `channelkit-github = "=0.1.0-alpha.7"` with `channelkit = "=0.1.0-alpha.8"`.

## Post an issue comment

```rust,no_run
use channelkit::{Adapter, Content, ConversationKey, Provider};
use channelkit_github::GitHub;

pub async fn example() -> channelkit::Result<()> {
    let github = GitHub::new(
        "installation-42",
        "owner/repo",
        "host-resolved-token",
        "host-resolved-webhook-secret",
        "assistant[bot]",
    )?
    .app_installation(42);
    let issue = ConversationKey::new(
        Provider::Github,
        "installation-42",
        "owner/repo",
        Some("issue:12".into()),
    )?;
    let sent = github
        .post(&issue, Content::Markdown("Working on this.".into()))
        .await?;
    github.react(&sent.messages[0], Some("👍")).await?;
    Ok(())
}
```

## Setup and identity

Create a GitHub App with repository issue and pull-request read/write permissions,
install it in the designated repository, and subscribe its webhook to issue comments
and pull-request review comments. Configure a strong webhook secret and route the raw
body plus `X-Hub-Signature-256` and `X-GitHub-Event` to `receive`. Construction is scoped
to one repository; `app_installation` additionally pins the installation ID.

The constructor accepts installation access tokens or other appropriately scoped
GitHub credentials. For GitHub App token expiration, supply a host-owned
`channelkit::http::provider::TokenProvider`; it resolves a token before every request.
Channelkit does not create, encrypt, or refresh installation credentials itself.
`from_env` reads `GITHUB_REPOSITORY`, `GITHUB_TOKEN`, `GITHUB_WEBHOOK_SECRET`, and
`GITHUB_BOT_USERNAME`. It does not provision an app.

## Choose a conversation

Use `owner/repo` as `ConversationKey.channel`. Keep the message namespace when saving receipts.

| Destination | Thread key | Message ID |
| --- | --- | --- |
| Issue or pull request timeline | `issue:NUMBER` | `comment:ID` |
| Code review discussion | `review:PR_NUMBER:ROOT_COMMENT_ID` | `review:ID` |

A root review comment requires a source-code location, so this adapter replies to
existing review threads rather than creating arbitrary new review roots.

## Host integration and limits

`receive` verifies raw-body HMAC, repository, and optional installation scope. It
normalizes comment create/edit/delete events and filters bot authors. The semantic
event ID hashes authenticated body bytes; changing the unsigned delivery header
cannot bypass deduplication. Accept work in the host before returning the suggested
HTTP response; parsing neither launches a handler nor acknowledges durable acceptance.

Text, Markdown, and static cards become Markdown comments; interactive cards are
unsupported. Comment bodies are bounded to 65,536 bytes. Mentions identify the
configured bot; this does not grant tool authorization. No typing, attachments, or
native token streaming are advertised. Core streaming buffers bounded text before
posting one comment. Empty/malformed accepted responses and ambiguous HTTP outcomes
return `DeliveryUnknown` without an automatic resend.

### Edit and react

Edit, delete and reaction operations fetch the target comment and check its issue or
review root before mutation. Reactions support GitHub's native reaction set;
`remove_reaction` requires the provider reaction ID. `react(None)` is unsupported
because a message alone does not identify which of several reactions to remove.

### Read history

Native history uses page cursors and GitHub's next-page link, preserving bot authors
and filtering review comments to the requested root. GitHub supplies no general
reaction-added webhook; use host polling if incoming reaction feedback is required.
The REST API version is pinned to `2026-03-10`.

## Verification

```sh
cargo test -p channelkit-github
```

The local suite covers signed ingress,
repository/installation isolation, namespaced IDs, CRUD, reactions, and paginated
HTTP contracts against real loopback sockets. Designated live credentials and actual
GitHub-origin comment/edit/delete traffic remain required for live release proof.

## References

[Chat SDK GitHub semantics](https://chat-sdk.dev/adapters/official/github),
[GitHub webhook verification](https://docs.github.com/en/webhooks/using-webhooks/validating-webhook-deliveries),
and [GitHub comments API](https://docs.github.com/en/rest/issues/comments).
See the [shared integration guide](https://docs.rs/channelkit/0.1.0-alpha.8/channelkit/guide/).
