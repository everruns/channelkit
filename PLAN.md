# Channelkit Rust library implementation plan

Channelkit will provide the Rust equivalent of AgentChat and Chat SDK: one channel coordination API for conversations, messages, subscriptions, reactions, interactive replies, media, and agent output across messaging platforms. The first public release must support Slack and WhatsApp Business Cloud API. The
authorized development expansion also includes Discord, Teams, GitHub, Linear, X,
and Web; each external provider needs its own live release evidence. Everruns is the first adopter and integration proving ground.

The public semantics follow the two reference libraries. Bashkit supplies repository, knowledge, documentation, and release conventions. Everruns supplies useful Rust provider implementations and demanding adoption tests; its sessions, turns, storage schema, authorization, and execution engine do not become Channelkit concepts.

**Library boundary:** Channelkit is an embeddable Rust library. It ships no service, database, database driver, migrations, durable queue, inbox/outbox, or recovery worker. Applications own their server and any persistence or durable processing. Optional state hooks and bounded in-memory coordination support the reference libraries' subscription semantics without introducing infrastructure.

On November 2, 2026, the maintainer requested an initial alpha registry release with
Teams deferred. `release/scope.json` and the [release process](knowledge/operations/release.md)
define that prerelease scope; the complete v0.1 requirements below remain open.

Status: release target with an implemented development snapshot. Research date: October 12, 2026. See [verification status](knowledge/operations/status.md) for implemented scope, evidence, and remaining requirements. Examples in this plan describe the target API; executable guides describe the current API.

Initial development uses direct merges to main and clear Conventional Commit messages. Channelkit does not accept pull requests during this phase; opening contributions is a later, explicit decision once the library is stable.

## 1 Product requirements and channel policy

1. Build an async Rust library that works with any application-owned agent runner. An echo bot must require no model provider, Everruns dependency, or hosted service.
2. Make `Channels`, `Channel`, `Thread`, `Message`, `User`, and `SentMessage` the public vocabulary. `Channels` coordinates configured adapters and dispatches events to application handlers. A thread has subscription, history, state, and posting operations. A message has a stable reference, author, content, attachments, and reply context.
3. Offer event handlers for new mentions, direct messages, subscribed messages, reactions, actions, commands, and message lifecycle changes. Offer an AgentChat-style catch-all message handler for applications that want one callback.
4. Support agent behavior explicitly: streaming output, working indicators, progress, feedback, contextual replies, cancellation signals, and correlated delivery receipts. Application code owns model execution and approval decisions.
5. Make Slack and WhatsApp equally required for v0.1. Their native differences must remain visible through capabilities, limits, and typed failures.
6. Support single-installation bots and several installations in one process. Include installation identity in every conversation, state, deduplication, cache, and credential lookup key.
7. Provide in-process coordinator use and direct adapter embedding. Neither mode requires a database or service. Everruns can use an adapter without running a second subscription dispatcher, session system, queue, or history store.
8. Require executable examples, integration contracts, and real-provider proof before release. A missing live test prerequisite cannot produce a passing live release gate.
9. Publish excellent human and agent documentation from canonical sources, including a maintained integration skill.
10. Enforce the library boundary in package/dependency checks: no database backends or drivers, migrations, service binaries, or durable-job infrastructure in published Channelkit packages. Executable examples are consuming applications, not a shipped Channelkit service.

**Permanent project policy:** Telegram and other Russian messaging channels are excluded. This includes built-in adapters, optional features, transitive channel SDKs, examples, plugins, tests claiming support, documentation recommendations, and roadmap entries offering future support. The approved official provider IDs are `slack`, `whatsapp`, `discord`, `teams`,
`github`, `linear`, `x`, and `web`. The six-provider expansion was authorized on
October 27, 2026; it preserves the permanent exclusion policy.

Keep the approved-provider registry closed and explicit. Configuration rejects unknown providers; there is no arbitrary provider-name loader or plugin marketplace. Any future channel requires an explicit allowlist change and an ownership/origin review under this policy. Custom HTTP transports and same-provider adapters remain possible without adding a new provider identity.

CI will compare provider enums, Cargo features, published packages, example metadata, generated capability tables, and skill discovery with the approved registry. Maintain a separate denied dependency/alias list for prohibited channel SDKs. Policy prose and negative tests may name excluded channels; a blanket text search must not reject the policy itself. These guarantees cover this repository and its official artifacts, not independent modifications of open-source code.

## 2 What to take from the references

| Reference | Observed design | Channelkit decision |
| --- | --- | --- |
| [AgentChat architecture](https://github.com/BerriAI/agentchat/blob/fb892cb8945af17b2e6dbe7aa1563daeb15cfcad/docs/architecture.md) | Normalized messages, handler context, conversation operations, optional provider capabilities, and application-owned agent execution; direct adapter binding is supported. | Preserve a small integration surface and a single-callback option. Keep providers independent of agent frameworks. |
| [Chat SDK event handling](https://chat-sdk.dev/docs/handling-events) | Threads, explicit subscriptions, separate DM/mention/subscription routes, reaction handlers, and interactive actions. | Use this as the primary conversational model. Make routing precedence documented and executable. |
| [Chat SDK public contracts](https://github.com/vercel/chat/blob/1e7a61e69edfe8a922fe4064eb2b6fccac3d06ca/packages/chat/src/types.ts) | Posting, message references, history, state adapters, reactions, rich content, and streaming across provider adapters. | Provide idiomatic Rust equivalents with structured IDs and explicit unsupported operations. |
| [AgentChat WhatsApp](https://github.com/BerriAI/agentchat/blob/fb892cb8945af17b2e6dbe7aa1563daeb15cfcad/docs/whatsapp.md) | Signed webhooks and contextual text replies; several richer operations are intentionally outside its interface. | Go beyond text echo in initial coverage: reactions, interactive replies, media, templates, and delivery events. |
| [Chat SDK WhatsApp implementation](https://github.com/vercel/chat/blob/1e7a61e69edfe8a922fe4064eb2b6fccac3d06ca/packages/adapter-whatsapp/src/index.ts) | Buffered output, reaction operations, templates, and provider identity handling. | Preserve native semantics rather than pretending WhatsApp has Slack-style threads or edits. |
| [Bashkit agent guidance](https://github.com/everruns/bashkit/blob/272054df93eaa783b131009ae22e36076acfeb7a/AGENTS.md) | Indexed knowledge, runnable examples, local quality commands, deliberate feature testing, and green CI before merge. | Adopt the engineering conventions, adapted to a public messaging library. |
| [Bashkit documentation](https://github.com/everruns/bashkit/blob/272054df93eaa783b131009ae22e36076acfeb7a/knowledge/operations/documentation.md) | Crate-contained Rustdoc guides, canonical Markdown, generated agent surfaces, and drift checks. | One maintained source per guide; verify GitHub, docs.rs, site, and skill artifacts together. |
| [Bashkit releases](https://github.com/everruns/bashkit/blob/272054df93eaa783b131009ae22e36076acfeb7a/knowledge/operations/release-process.md) | Prepare, prove packaging, merge, publish, and verify actual registry artifacts. | Use the same lifecycle, initially limited to Rust crates and documentation. |

Channelkit is not a line-for-line port. Rust ownership, errors, streams, and concurrency need their own contracts. Favor familiar bot semantics over adopting Everruns' runtime vocabulary.

### Additional library comparison

These libraries inform Rust ergonomics and provider mechanics. They do not replace AgentChat and Chat SDK as the primary semantic references, add dependencies automatically, or expand initial channel coverage.

| Library and primary reference | Observed pattern | Shape to adopt |
| --- | --- | --- |
| [Slack Bolt acknowledgement](https://docs.slack.dev/tools/bolt-js/concepts/acknowledge/) and [listener middleware](https://docs.slack.dev/tools/bolt-js/concepts/listener-middleware/) | Request acknowledgements are time-sensitive; listeners can filter and share contextual logic. | Separate a bounded synchronous response path from asynchronous handler dispatch. The host owns acceptance and any durable handoff. Add explicit filters and authorization hooks without making every message handler acknowledge HTTP. |
| [Slack Morphism](https://github.com/abdolence/slack-morphism-rust) and its [Axum example](https://github.com/abdolence/slack-morphism-rust/blob/master/examples/axum_events_api_server.rs) | Typed Slack events/commands, shared client/environment, and HTTP integration. | Keep typed provider extensions and injectable transport. Evaluate it as an internal Slack client candidate against the required streaming, egress, MSRV, license, and dependency contracts before choosing reuse over a narrow client. |
| [Poise](https://docs.rs/poise/0.7.1/poise/) | Commands use typed Rust parameters and application data; macros generate command definitions registered explicitly. | Typed handler contexts and shared data, optional metadata-generating macros, and explicit registration. Keep command parsing independently testable and avoid importing Discord-specific assumptions into the public model. |
| [PyWa handlers](https://pywa.readthedocs.io/en/latest/content/handlers/overview.html), [filters](https://pywa.readthedocs.io/en/latest/content/filters/overview.html), and [updates](https://pywa.readthedocs.io/en/latest/content/updates/overview.html) | Separate message/action/status types, composable filters, and first-matching-handler behavior by default. | Typed event routes, composable filters, and deterministic first-match behavior inside the selected route. Avoid a priority-number system or treating status updates as messages. |
| [Axum shared state](https://docs.rs/axum/latest/axum/#sharing-state-with-handlers) | Application state is explicit and type checked; closures and extractors offer different levels of ergonomics. | Distinguish shared application data from optional coordination-state hooks. Start with a typed context; add extractor syntax only when it removes demonstrated boilerplate. |

Keep a linked **Sources of inspiration** section in `README.md`, covering the primary references and these additional influences. Credit Bashkit for engineering conventions and Everruns for provider/adopter experience separately from API semantics. Do not imply dependency, endorsement, or extra channel support from an inspiration credit. Retain applicable notices when reusing code.

### Recommended API shape after comparison

Keep `Channels` as a small coordinator over typed adapters and familiar conversation objects. Its configuration has two distinct concepts:

- `.data(app_data)` supplies application services/configuration shared by handlers. It is held through shared ownership and is optional for simple bots.
- `.state(state_provider)` optionally replaces bounded in-memory subscription/coordination state with host-supplied hooks. It is not a database configuration API. Hosts that own deduplication or history can supply those separately or use adapters directly.

Handlers take owned, lightweight contexts such as `MessageContext<AppData>`, `ReactionContext<AppData>`, and `ActionContext<AppData>` with a default data type of `()`. Preserve normalized event values as separately usable types for direct embedding and tests. Contexts expose the relevant event, conversation operations, cancellation, and `data()` without forcing users to downcast a global type map or write clone-heavy closure wrappers. Handler failures reach a structured error hook while retaining the underlying error source; an error hook does not silently retry side effects.

Use `.on_message(handler)` for the simple default route, specialized mention/DM/subscription/action/reaction handlers when needed, and `.on_message_matching(filter, handler)` for ordinary filtered messages. Filters compose with named `and`, `or`, and `not` operations. An event-type-specific filter examines already normalized data; network authorization belongs in an explicit asynchronous before-dispatch hook. Within the ordinary-message route, filtered handlers run in registration order and the first match consumes the message; the default handler runs only when none match. The DM/subscription/mention precedence still applies first.

Keep provider identity validation and signature verification outside user middleware. Asynchronous authorization/filtering must not delay the acknowledgement path beyond its provider budget. The host chooses when work has been accepted and whether that acceptance is durable. A host can reject application dispatch after accepting receipt; this is different from returning provider-authentication failure.

This refined example is proposed syntax:

```rust
let channels = Channels::builder()
    .adapter(slack)
    .adapter(whatsapp)
    .data(app_data)
    .on_message(handle_message)
    .on_reaction(handle_reaction)
    .on_error(report_handler_error)
    .build()?;
```

The target is a simple default route with richer APIs available incrementally: typed actions instead of repeated strings, ordinary builders alongside macros, and explicit capability failures rather than a universal operation that silently changes meaning. Avoid adding a separate workflow engine, global handler discovery, obligatory extractor machinery, or automatic command registration with providers.

Before stabilizing this shape, milestone 1 must compile and run consumer prototypes for echo, typed application data, mention/subscription routing, filtered fallback, typed action/card, streaming/cancellation, and direct adapter embedding. Compare builder and macro forms for readability, compiler diagnostics, ownership friction, number of exposed concepts, and ease of offline tests. Select the simplest API that satisfies every scenario; collect baseline compile costs for optional procedural macros. This is the acceptance test for API shape, not a claim that a paper design is already optimal.

## 3 Initial feature coverage

The matrix below is a release requirement, not a claim of implemented support. `Conditional` means the operation has explicit requirements checked before sending. Provider feature claims need fixture coverage and live evidence where the feature can be exercised.

| Operation | Slack v0.1 | WhatsApp v0.1 |
| --- | --- | --- |
| Receive text | Mentions, DMs, subscribed threads | Business-number conversations via signed webhooks |
| Reply and quote context | Native thread replies | Contextual reply to a message |
| Conversation identity | Workspace, installation, channel, root timestamp | Business installation, phone-number ID, canonical user identity |
| Subscribe and unsubscribe | Follow a thread | Library subscription to the logical customer conversation |
| Read history | Paginated provider history plus explicit local history | History observed and retained by the application/library; no remote-history claim |
| Send formatted text | Markdown rendering with notification fallback | Supported WhatsApp formatting with explicit degradation |
| Long output | Bounded splitting preserving Markdown structure | Bounded text splitting with per-part receipts |
| Progressive agent output | Native stream when context permits; controlled post/edit fallback | Bounded buffering and final send |
| Working indicator | Agent-surface status; optional reaction in channel threads | Conditional typing/read operation with inbound message context |
| Likes and reactions | Add/remove; receive added/removed events; custom emoji preserved | Set/clear; receive reaction state updates; Unicode emoji |
| Explicit feedback | Slack thumbs-up/down feedback control and ordinary reactions | Ordinary reactions or configured reply-button feedback |
| Interactive replies | Block Kit buttons and selections | Reply buttons, lists, and template quick replies |
| Commands | Signed slash-command requests with explicit response/acknowledgement | Optional application-defined text commands; no native slash-command claim |
| Edit and delete sent messages | Supported with ownership checks | Explicitly unsupported in the initial Cloud API adapter |
| Attachments received | Metadata and bounded lazy authenticated download | Metadata and bounded lazy media download |
| Media sent | Modern external upload workflow | Supported image/audio/video/document upload and send |
| Delivery events | API acceptance and observable message reference | API acceptance, sent/delivered/read/failed webhook events |
| Agent controls | Stop, title/context updates, and supported agent-surface lifecycle | Application-defined actions; no native Slack-style stop/session surface |
| Proactive messaging | Host-authorized destination and scope | Conditional approved-template send outside reply window |
| Setup | Manifest builder, scopes, webhook, credential resolver | GET verification challenge, signed POST, business-account subscription, pinned Graph version |
| Local transport | HTTP webhook; optional Socket Mode | HTTP webhook with documented HTTPS tunnel setup |

Slack native streaming and feedback controls are documented by [Slack](https://docs.slack.dev/reference/methods/chat.startStream/) and [its feedback element reference](https://docs.slack.dev/reference/block-kit/block-elements/feedback-buttons-element/). WhatsApp template/reply-window, identity, and attachment behavior are described in the [current adapter guide](https://chat-sdk.dev/adapters/official/whatsapp). Treat provider limits as maintained adapter data, not constants scattered through application code.

Core v0.1 rich content is deliberately small: text/Markdown, a card with title/body/fields, buttons, a choice list, and attachment references. Render these into Block Kit or WhatsApp interactive messages. Preserve provider-specific rich content through typed adapter extensions. Unsupported richness returns a render report or a caller-selected text fallback; interactive approval controls must never silently degrade into an unrelated action.

Scheduled sends, modals, charts, polls, WhatsApp commerce/Flows/groups, language bindings, and more approved channels are outside v0.1. They must not delay the complete Slack and WhatsApp baseline.

## 4 Public API and message semantics

### Objects and contracts

| Public concept | Contract |
| --- | --- |
| `Channels` | Coordinates adapters, in-process subscriptions, routing, and handler lifecycle. Optional host state hooks and typed application data are separate; no database or service is required. |
| `Channel` | A provider conversation container; exposes channel information and permitted posting/history operations. |
| `Thread` | Reply context with `post`, `subscribe`, `unsubscribe`, `history`, and scoped state. WhatsApp supplies a logical conversation, not a fabricated native thread. |
| `Message` | Immutable incoming message: reference, user, content, attachments, timestamp, mention/DM context, and optional reply reference. |
| `MessageContext<AppData>` | Bundles message, thread, channel, local/native history choices, cancellation, and typed application data for the AgentChat-style callback. |
| `SentMessage` | Confirmed provider reference or a group of references after splitting; supports permitted edits, deletion, and reactions. |
| `ReactionEvent` | Actor, target reference, native emoji, normalized emoji when known, and add/remove/set semantics. |
| `ActionEvent` | Stable action ID, selected value, actor, source message, and provider acknowledgement requirements. |
| `CommandEvent` | Command name, argument text, actor, scoped conversation, and provider response context; separate from ordinary messages. |
| `FeedbackEvent` | Opt-in projection of a reaction or feedback action onto a correlated bot reply; preserve the source and actor. |
| `Capabilities` | Reports native, emulated, conditional, and unsupported operations, including relevant limits and scope requirements. |
| `HistoryPage` | Messages, cursor, origin, completeness/truncation, and any partial-fetch failure. |
| `DeliveryReceipt` | Operation ID, acceptance state, provider message references, and any later delivery state. |

Use structured, versioned identifiers. A `ConversationKey` includes installation, provider, conversation, and optional thread. Slack timestamps remain opaque strings, never floating-point values. A message reference is not globally unique without its provider and conversation scope. Display names never serve as authorization keys.

`Channels` is the public entry point, with `ChannelsBuilder` for configuration. The name describes channel coordination and event dispatch; application code supplies the agent runner. Keep the reference libraries' conversation and subscription semantics under this naming.

### Event routing

Follow Chat SDK's precedence: a registered DM handler takes priority for DMs; subscribed threads go to the subscription handler; mentions in unsubscribed threads go to the new-mention handler; ordinary unmatched messages go to explicitly registered pattern/default handlers. A handler subscribes when it wants future messages without another mention. Subscriptions use bounded in-memory state by default; persistence exists only if the host supplies state hooks.

Document a clean Rust behavior for DMs without a dedicated DM handler: use subscription routing, then the general message route. Do not introduce the TypeScript SDK's backward-compatibility treatment of a DM as a mention into a new Rust API.

`on_message` is the alternate AgentChat-style default route, not an observer that causes a second agent invocation after a specific handler. Reject ambiguous registrations or document a deterministic route at registration time. Several non-consuming observers may receive the same event, but only one message route initiates a reply workflow by default.

Reactions, feedback actions, commands, edits/deletes, status receipts, and control signals are separate event routes. They do not become fresh user messages or automatically invoke a model. Bot/self filtering is configurable for observation, with self-response loops blocked by default.

Proposed API shape, subject to compiled API tests in milestone 1:

```rust
let channels = Channels::builder()
    .adapter(slack)
    .adapter(whatsapp)
    .on_new_mention(|ctx| async move {
        ctx.thread().subscribe().await?;
        ctx.thread().post("I can help with that.").await?;
        Ok(())
    })
    .on_subscribed_message(|ctx| async move {
        let answer = run_my_agent(ctx.message(), ctx.history()).await?;
        ctx.thread().post(answer).await?;
        Ok(())
    })
    .on_reaction(|ctx| async move {
        record_feedback(ctx.event()).await
    })
    .build()?;
```

This sketch is an API design target, not an implemented or runnable example. The real quickstart will use a deterministic runner and explicit error types, then show a model-backed runner separately.

### Macros for API ergonomics

Provide macros where they remove repetitive configuration or make message structure easier to see. Keep ordinary builders, functions, and traits as the complete underlying API. Macro and builder users must get the same routing, validation, capability checks, and delivery behavior.

**`channels!` for registration.** A small declarative macro can group adapters and handlers without a long builder chain:

```rust
let channels = channelkit::channels! {
    adapters: [slack, whatsapp],
    on_new_mention: handle_mention,
    on_subscribed_message: handle_followup,
    on_reaction: handle_feedback,
}?;
```

Expand into the existing `ChannelsBuilder` methods and return their ordinary `Result<Channels, ConfigError>`. Support optional `data: app_data` and `state: state_provider`; no persistence argument is required. Evaluate supplied expressions once in documented source order, and accept ordinary async functions or closures. Report unknown or duplicate configuration fields at their call site. Registration remains explicit; the macro does not scan modules or register handlers globally.

**`card!` for structured messages.** Let the message read as a small document rather than a chain of setters:

```rust
let content = channelkit::card! {
    title: "Choose the next step",
    body: "Would you like a summary or the full report?",
    actions: [
        Button::new("summary", "Summary"),
        Button::new("report", "Full report"),
    ],
}?;

ctx.thread().post(content).await?;
```

Produce the same typed card and construction errors as its builder. Support runtime expressions and optional fields/choice lists through a small, documented grammar. Provider limits remain validated by the adapter; a macro cannot prove that a runtime value fits both providers. Keep action construction explicit so the DSL does not acquire a second interaction or authorization model.

**Typed action IDs through a derive.** Prototype an opt-in derive when the typed action contract is established:

```rust
#[derive(channelkit::Actions)]
enum ReportAction {
    #[action(id = "summary")]
    Summary,
    #[action(id = "report")]
    FullReport,
}
```

Generate the public action-ID trait implementation, explicit wire-ID parsing, and typed action dispatch helpers. This removes duplicated strings between message construction and handlers. Initial support covers fieldless enums; parameters and sensitive decision state stay in the normal typed payload/server-state contracts. Unknown IDs return a typed error, and duplicate literal IDs fail compilation. Require explicit wire IDs so renaming a Rust variant cannot silently break an existing interaction.

Use `macro_rules!` for configuration/card syntax where sufficient, as described in the [Rust Reference](https://doc.rust-lang.org/reference/macros-by-example.html). A custom derive requires a separate [procedural macro crate](https://doc.rust-lang.org/reference/procedural-macros.html). If the prototype earns its place, add optional `channelkit-macros`, re-export the derive behind `channelkit`'s `macros` feature, and keep it free of provider/runtime dependencies. Validate parser dependencies and compile cost during bootstrap. The derive is a candidate, not a reason to delay the two useful declarative macros.

Prototype these APIs in milestone 1 with real consuming examples before stabilizing their syntax. Test macro/builder equivalence, expression evaluation and ownership, captured state, crate renaming, fully qualified paths, feature combinations, and MSRV. Compile-fail fixtures cover malformed syntax, unknown/duplicate fields, duplicate action IDs, and wrong handler/event types; diagnostics should identify the user's input rather than an opaque expansion. Positive examples must work without state hooks or infrastructure. Macro expansions must not log credentials, add implicit retries, spawn hidden runtimes, or bypass capability checks.

Handler attributes such as `#[on_message]` can be revisited if they remove demonstrated wrapper/extractor boilerplate. Ordinary async functions already fit `.on_message(handler)`, so automatic discovery or mandatory annotations do not belong in the initial API. Avoid macros that merely rename `format!`, `vec!`, or a straightforward method call.

All macro snippets above are proposed syntax, not implemented examples. Document both the macro and expanded builder form so applications and coding agents can choose either.

### Agent output and feedback

`Thread::post` accepts text, rich content, or a Rust stream of text/progress items. Adapter capabilities select native streaming, post/edit, or buffering. Bound buffered bytes and operation duration. Cancellation closes streams and working indicators, records partial output, and returns its delivery state. Never attempt a fallback send after an ambiguous native start unless the existing message can be reconciled.

Provide `Message::react`/`SentMessage::react`, clear/remove operations, and a `like` convenience for thumbs-up. Preserve Slack aliases/custom emoji and WhatsApp Unicode variants. WhatsApp sets one actor's reaction on a target: a replacement or clear may lack the previous emoji. Represent that unknown state explicitly rather than inventing a removed emoji or an increment/decrement count.

Feedback is distinct from permission. A thumbs-up can record satisfaction with a correlated reply; it does not authorize deployment, spending, or tool execution. Approval examples use explicit actions, application-owned requester authorization, expiry, and replay protection. Sensitive bindings stay in trusted server state behind opaque action IDs. Authenticate the provider request and validate the actor and pending action before applying a decision.

Expose concise, scoped operation schemas and safe receipts for applications that wrap posting, reacting, editing, and fetching attachments as agent tools. Credentials and raw administrative API responses do not reach a model. An MCP server is optional future integration, not a dependency of the library; the initial integration skill and typed operation schemas satisfy agent discoverability.

## 5 Library architecture and host responsibilities

### Package boundaries

Start with three publishable packages and one development package:

| Package | Responsibility |
| --- | --- |
| `channelkit` | Public objects, adapter/state-hook contracts, routing, bounded in-process coordination, and rendering primitives. No database, concrete provider, or agent-framework dependency. |
| `channelkit-slack` | Slack authentication, wire payloads, normalization, capabilities, rendering, API calls, streaming, manifest, and optional Socket Mode. |
| `channelkit-whatsapp` | Cloud API authentication, webhook batches, user identity, rendering, reactions, templates, media, and delivery receipts. |
| `channelkit-test-support` | Shared adapter/state-hook conformance harness, provider simulator, fixture helpers, and controlled clock/transport; initially `publish = false`. |

The optional `channelkit-macros` package is added only if the typed-actions derive prototype is adopted. Declarative `channels!` and `card!` macros live in `channelkit` and do not need a separate package.

Keep Axum helpers behind an optional integration feature and out of core contracts. Provider adapters accept raw request bytes, method/query/headers and return transport-neutral results. An application example owns its HTTP server and shutdown; Channelkit does not launch a server or daemon. Support injected HTTP transports, clock, credentials, and retry policy for host egress controls and deterministic tests. Socket Mode connection tasks have explicit application-controlled start/shutdown.

Use the existing Rust ecosystem for HTTP/TLS, HMAC, serialization, and async execution. Candidate dependencies are Tokio, Serde, thiserror, futures, reqwest/rustls, and HMAC/SHA-256. No SQL client, ORM, database backend, or migration tooling belongs in the library. Verify API fit, license, MSRV, binary/compile impact, and the dependency graph in milestone 0; do not copy Bashkit's entire dependency set or add a vendor SDK by default.

### Two composition modes

**In-process coordinator:** `Channels` supplies subscription routing, bounded local deduplication/observed history, and ordered async handler dispatch inside the caller's process. Its default coordination state is in memory and disappears on restart. The application controls lifecycle, request acceptance, and cancellation. Hosts can replace narrow state/history/deduplication hooks when needed; no hook implementation or external infrastructure is mandatory.

**Direct adapter:** the host calls verification/normalization and provider operations directly. It supplies installation context and owns intake, ordering, history, subscription policy, and delivery recovery. No `Channels` instance is required. Everruns uses this mode and maps Channelkit events into its own existing contracts.

The modes share provider behavior and the same adapter conformance suite. There is no separate Slack implementation for the convenient and embedded APIs.

### Intake and dispatch boundary

```text
application receives provider request
    -> resolve configured installation
    -> library bounds/verifies raw bytes and normalizes typed events
    -> application accepts work using its chosen execution or queue policy
    -> application sends the library's provider acknowledgement response
    -> library or application dispatches message/reaction/action/control handler
    -> library performs provider operation and returns typed receipt
    -> application retains receipt or resumes work if its product needs recovery
```

Expose verification/normalization, acknowledgement construction, and dispatch as composable operations. Challenges and verified no-op events can return directly. For normal events, the application decides when work is accepted and sends success only after that policy succeeds. A simple example may accept bounded in-process work; Everruns can hand off durably through its existing host. Return typed capacity/acceptance errors so the HTTP integration can choose the appropriate response. The library never labels an in-memory handoff durable.

Use separate keys for transport redelivery and semantic event duplication. For Slack, mention and message envelopes for the same `(installation, channel, message_ts)` must not cause two message workflows. Reaction keys also include actor/target/change identity; reusing a message-only key would discard legitimate reaction changes. WhatsApp processes every supported entry/change/message/status in a batch, not just its first element.

In-process dispatch serializes work per conversation with a bounded pending limit and explicit backpressure; it does not silently drop a follow-up while a handler is running. Different conversations can run concurrently under global and per-installation bounds. Subscriptions are checked at dispatch so a just-created subscription applies to the next message. This pending work is transient. Distributed scheduling, durable queues, leases, and retry workers belong entirely to the host. Document provider-time ordering versus local acceptance order: a provider cannot guarantee that all earlier events have already arrived.

Optional state hooks cover scoped subscription and small coordination values; optional history and deduplication hooks have separate, narrow contracts. Provide bounded memory implementations and test doubles. Do not turn these hooks into a durable-work database interface. Context data, remote history, local observations, and host-persisted history remain distinct.

Cancellation reaches the handler and open output stream explicitly. The host owns replay records, stream checkpoints, receipts, and any restart recovery; the library returns the references and outcomes it needs. A replayed normalized event is different from a new inbound HTTP request: fresh provider requests always undergo current verification. Raw secrets/signatures never enter conversation history.

### Delivery guarantees

The library guarantees its documented verification, normalization, in-process routing, and operation-result behavior. Persistence, cross-process deduplication, crash recovery, and durable acceptance depend on the host and are not library guarantees. Do not promise exactly-once external delivery. A timeout after a provider accepted a post can leave its result unknown.

Distinguish `NotSent`, `Accepted`, `DeliveryUnknown`, and later delivery failure. Retry reads and operations proven safe to repeat. For a non-idempotent send, expose provider correlation/reconciliation operations when available; otherwise return `DeliveryUnknown` for the host policy. No blind retry that might duplicate a user-visible reply. Split-send results expose confirmed part references and the failed/unknown part so a host can choose whether and how to resume.

Typed failures include invalid configuration/signature, unsupported operation, missing scope, rate limit with bounded retry advice, closed reply window, unavailable media, ambiguous delivery, and transport failure. Preserve provider codes in sanitized diagnostics. Never turn missing credentials into a logged fake success.

### History and identity

Expose native history separately from observed history and return completeness. A bounded or interrupted backfill states why it is partial. Optional fallback is caller-selected and reports the fallback source. WhatsApp local history cannot be described as the user's complete remote conversation.

Slack pagination and backfill must account for installation category. Commercially distributed non-Marketplace apps can have a one-request-per-minute and 15-item limit on replies; do not make a long initial backfill part of the acknowledgement path. See [Slack's current method reference](https://docs.slack.dev/reference/methods/conversations.replies/).

WhatsApp user identity supports phone-based IDs and business-scoped IDs without assuming a phone number is present. Scope aliases and identity rotation by business/installation; use only authenticated provider relationships to join identities. Expose identity updates and host-resolvable canonical IDs so applications can preserve continuity across restart. Bounded in-memory aliases last only for the current process. Test phone-only, ID-only, both identifiers, changed identifiers, and collision attempts. The [current WhatsApp adapter guide](https://chat-sdk.dev/adapters/official/whatsapp) describes these identity cases.

## 6 Provider implementation details

### Slack

Implement Events API and interactivity verification over the original bytes with a constant-time HMAC check and bounded timestamp skew. Form-encoded interaction bodies and JSON events take the same authentication path. Slack's [request verification guide](https://docs.slack.dev/authentication/verifying-requests-from-slack/) specifies these requirements.

Support public/private channel mentions, DMs, thread replies, attachment-only messages, reaction events, slash commands, supported edit/delete lifecycle events, and installation revocation. Resolve workspace/enterprise identity and configured conversation scope before dispatch. Command/action acknowledgements have a small synchronous response path; the host accepts and schedules long-running application work. Native agent surface events stay in a Slack extension, with neutral context/control projections where meaningful.

Implement posting, editing/deleting owned replies, add/remove reaction, paginated history, narrow user lookup, and modern file uploads. Share one Web API transport and exact-code error classifier. Enforce payload and media bounds before construction/download; preserve open code fences when splitting. Return all provider message references and caller correlation metadata.

Streaming supports native start/append/stop with one serialized writer and confirmed append cursor. Handle expiry, cancellation, terminal cleanup, and a provider's unsupported native method. A post/edit fallback is explicit and rate-aware. Agent status/title/progress controls are conditional on the actual surface and scopes; arbitrary internal tool names never become status text automatically.

Generate a minimal manifest for requested capabilities, with separate optional agent/reaction/media scopes and event subscriptions. Supply single-installation setup first and an installation/credential resolver for multi-workspace hosts. OAuth helpers cover state validation, installation lookup, token refresh/revocation, and rotation where enabled; the host owns encrypted credential storage. Socket Mode shares normalization and routing with webhook mode and carries its own bounded acknowledgement lifecycle.

### WhatsApp

Use Meta's official Business Cloud API. The library does not require a phone-client automation bridge. Implement the GET verification-token challenge separately from signed POST verification with the app secret. Scope incoming `phone_number_id` and business-account metadata to the resolved installation.

Normalize text, media references, contextual replies, button/list/quick replies, reactions, system identity changes, and status receipts. Unknown event types are observable no-ops with bounded metadata. They must not crash the whole batch or masquerade as user text.

Implement free-form and contextual replies, reactions, interactive messages, approved-template sends, media upload/download, and opt-in read/typing calls. Typing requires an inbound message reference and can have a read-receipt side effect; make that explicit in the API and examples. Meta publishes the operation in its [official API collection](https://www.postman.com/meta/whatsapp-business-platform/request/lhf0duq/send-typing-indicator-and-read-receipt).

Keep Graph API version explicit and pinned to a tested supported version. Maintain a small upgrade playbook and fixture inventory. Expose the last customer-message time and a reply-window check; use the current inbound context or a host-supplied lookup when sending later, and let the provider remain authoritative. A template never silently substitutes for a free-form answer: callers select the template and language/parameters explicitly.

API acceptance produces a message reference; signed status webhooks can later report delivery/read/failure. Return typed correlated status events and a pure reconciliation helper; the host chooses retention. Out-of-order receipts cannot regress a delivered/read state to an earlier state; retain failure information without treating every status as a total linear ordering. WhatsApp may not report every terminal receipt, so live test deadlines distinguish missing evidence from proven delivery failure.

## 7 Everruns adoption

The source checkout inspected was `everruns` at `4fa77518fd3ae9d6a3a736c5c94589825912346d`, with a clean working tree. These locations identify current adoption seams:

| Everruns source | Relevant behavior | Adoption approach |
| --- | --- | --- |
| `crates/integrations/src/slack_channel/mod.rs` and `web_api.rs` | Existing reusable Slack driver and shared Web API/error handling | Extract provider mechanics and contract-test them; replace with a thin Channelkit adapter wrapper. |
| `crates/contracts/src/runtime/channel_driver.rs` | Framework-neutral request and inbound/control contracts | Map Channelkit objects into existing contracts in Everruns. Do not export these contracts from Channelkit. |
| `crates/core/src/channel_runtime/host.rs` and `store.rs` | Conversation binding, session port, accepted-event deduplication, pending delivery | Keep Everruns as owner. Use direct adapter embedding. |
| `crates/server/src/channels/slack/host.rs` | Tenant-aware Slack driver, response policy, backfill, per-turn planning | Keep tenant/session and response-policy decisions; delegate provider operations. |
| `crates/server/src/channels/slack/delivery/` | Rendering, progressive delivery, agent surface, message correlation | Extract provider behavior; preserve Everruns' turn planner and delivery ledger. |
| `crates/server/src/channels/slack/actions/` and `crates/contracts/src/slack_action.rs` | Agent operations cross a seam while tokens stay in the control plane | Preserve this boundary; call Channelkit within the credential-owning control plane. |
| `crates/server/src/channels/slack/approvals.rs` | Approval UI and requester binding | Keep authorization and pending approvals in Everruns; use Channelkit action/rendering primitives. |
| `crates/server/tests/slack_integration_test.rs` | Webhook/database integration and live Slack checks | Reuse scenarios, tighten live preflight, and add adopter tests against packaged Channelkit. |

Pinned source entry points: [Slack integration driver](https://github.com/everruns/everruns/blob/4fa77518fd3ae9d6a3a736c5c94589825912346d/crates/integrations/src/slack_channel/mod.rs), [channel host](https://github.com/everruns/everruns/blob/4fa77518fd3ae9d6a3a736c5c94589825912346d/crates/core/src/channel_runtime/host.rs), [Slack host driver](https://github.com/everruns/everruns/blob/4fa77518fd3ae9d6a3a736c5c94589825912346d/crates/server/src/channels/slack/host.rs), and [live integration tests](https://github.com/everruns/everruns/blob/4fa77518fd3ae9d6a3a736c5c94589825912346d/crates/server/tests/slack_integration_test.rs).

### Behaviors to preserve and improve

Preserve installation-specific bot identity, trusted conversation targets, external actor attribution, history truncation notices, pane-versus-channel presentation, correlation metadata, requester-scoped approvals, stop authorization, and direct-versus-explicit communication. A received event does not grant the agent access to arbitrary channels or permission to read everything named in its context.

The current Everruns server route verifies and acknowledges, then calls the host in `tokio::spawn`; durable delivery recovery exists farther downstream. Audit that intake gap during adoption and close it in Everruns where durable acceptance is required. This uses Everruns' existing persistence and lifecycle; no accepted-event store, queue, or recovery worker is introduced into Channelkit.

The lightweight integration driver can accept unsigned requests when its environment secret is missing and log replies as success without a token. Channelkit's production construction must fail on missing credentials; a simulator is a separate explicit test transport. Preserve ease of local testing without copying those success semantics.

The existing live test file requires credentials, but selected tests return successfully on `not_in_channel`. New live preflight must fail if channel membership, scopes, recipient access, or fixture setup prevents required coverage.

### Migration sequence

1. Capture current Slack fixtures and observable response behavior. Compare old and new normalization/rendering offline; never mirror live outbound side effects.
2. Use Channelkit for the lightweight `everruns-integrations` Slack driver through an Everruns-owned mapping layer.
3. Move the server's shared Web API calls, normalization, rendering, reactions, media, and stream primitives behind the same adapters in small changes following Everruns' own contribution workflow.
4. Retain existing endpoints, identities, session bindings, policies, approvals, and recovery records. Require an explicit migration only for a demonstrated data-contract need.
5. Add WhatsApp as a new Everruns channel using the same host and agent action seam, with reply-window/template behavior tested explicitly.
6. Exercise a disposable Everruns stack and designated Slack/WhatsApp test installations using Channelkit's packaged release candidate. Advance to the intended deployment only through the adopter's established release process.

A minimal application example must also pass without Everruns, a database, or a service dependency. This is the architectural test that prevents adopter requirements from replacing the reference libraries' semantics.

## 8 Repository and knowledge layout

```text
channelkit/
  Cargo.toml                 # workspace metadata and reviewed shared dependencies
  Cargo.lock
  rust-toolchain.toml         # deliberate stable/MSRV policy
  AGENTS.md                  # short entry point, invariants, commands, knowledge map
  CLAUDE.md                  # pointer to AGENTS.md
  README.md
  CONTRIBUTING.md
  SECURITY.md
  LICENSE
  CHANGELOG.md
  deny.toml
  justfile
  .github/
    workflows/               # CI, integration, live, fuzz, docs, release/publish
    ISSUE_TEMPLATE/
  crates/
    channelkit/{src,docs,tests,benches}/
    channelkit-slack/{src,docs,tests}/
    channelkit-whatsapp/{src,docs,tests}/
    channelkit-test-support/{src,fixtures}/
  examples/                  # runnable packages included in the workspace
  knowledge/
    index.md
    knowledge-contract.md
    log.md
    foundations/             # API, routing, identity, capabilities, host state hooks
    providers/               # Slack and WhatsApp contracts and limitations
    security/                # threat model and test obligations
    integrations/            # host embedding and Everruns mapping
    operations/              # tests, docs, live setup, releases, dependency upgrades
    status/                  # generated capability and scenario inventory
  docs/                      # site articles and operational guides
  skills/channelkit/{SKILL.md,references,agents}/
  site/                      # static public docs, canonical content imports
  scripts/                   # quality, knowledge, docs, fixture, policy, release checks
  fuzz/                      # targets and corpora, with bounded execution
```

Use MIT licensing consistent with the inspected Bashkit and Everruns workspaces. Preserve attribution/license notices when extracting code or adapting reference material. Rust API stability is a public contract: unlike Bashkit's internal-code guidance, compatibility needs a deliberate pre-1.0 policy, migration notes, and semver checks.

`AGENTS.md` directs contributors to relevant knowledge, prohibits excluded channels, explains the two composition modes, and lists local quality/live commands. Require matching knowledge/docs/tests when behavior changes; reproduce defects before fixes; never bypass checks; verify actual published artifacts before declaring a release complete. Keep executable invariants near source and detailed rationale in knowledge.

### Initial development and contribution policy

Channelkit does not accept pull requests until the maintainers explicitly open contributions after the library becomes stable. State this in `README.md`, `CONTRIBUTING.md`, and `AGENTS.md`. Issues and feedback can remain open; they do not imply that code contributions are accepted. No PR template or PR-dependent release automation is needed during this phase.

Make small changes on short-lived local branches, run the relevant local checks, and run branch CI when needed before landing. Merge directly into main through fast-forward or squash merges with clear Conventional Commit history. Use messages such as `feat(slack): support reaction events`, `fix(whatsapp): preserve conversation identity after rotation`, and `docs: explain host state hooks`. Keep behavior, tests, and knowledge together in the same change.

Run required CI on branch pushes and main. Review the diff before landing, fix failed checks, and require green main CI for releases. Direct merging changes the contribution workflow, not the quality or live-test gates. Reconsider public PR acceptance only through a recorded maintainer decision, then update the contribution docs and automation together.

Follow Bashkit's indexed OKF v0.2 knowledge convention: typed concept documents, directory-local indexes, resolving links, cross-links, stable threat/limitation identifiers, and machine-generated capability inventories with provenance. Internal knowledge records rationale and operations. Public documentation teaches users. Neither becomes a duplicate manually maintained API catalog.

Planned commands: `just check`, `just pre-push`, `just test`, `just test-integration`, `just test-live slack`, `just test-live whatsapp`, `just test-adopter`, `just coverage`, `just check-knowledge`, `just check-docs`, `just check-channel-policy`, `just check-library-boundary`, and `just release-check`. The current commands are listed in `justfile`; some aliases differ from these target names. Release-only gates must not be represented as passing until their prerequisites and evidence exist.

## 9 Test strategy and quality gates

### Deterministic coverage on every change

| Layer | Required evidence |
| --- | --- |
| Unit and serialization | IDs, scoped lookup, normalization, rendering, emoji mapping, limits, error codes, capabilities, and public value compatibility. |
| Routing contracts | DM/mention/subscription/default precedence; unsubscribe; reaction/control isolation; self-loop prevention; equivalent coordinator/direct-adapter behavior. |
| Handler ergonomics | Typed application data distinct from coordination state; filtered first-match/fallback; explicit authorization hooks; error-source preservation; and contexts easy to exercise through a simulator without infrastructure. |
| Adapter conformance | Shared behavior tests run against Slack and WhatsApp simulators. Every declared capability has positive and relevant negative scenarios; unsupported features fail honestly. |
| State-hook conformance | Bounded memory state and host test doubles run the supported hook contracts: subscriptions, expiry, isolation, optional observed history/deduplication, and error propagation. No database backend is included. |
| HTTP integration | Real local HTTP server, raw signed bytes, challenge/interaction requests, multi-entry batches, provider responses, retries, redirects, and media bodies. |
| Concurrency and failure | Duplicate delivery, busy conversation, backpressure, state-hook failure, interrupted send, unknown receipt, split-send partial results, stream races, and cancellation. Host-owned crash recovery is covered separately in adopter tests. |
| Security | Wrong installation, forged/replayed requests, cross-tenant IDs, stale/foreign actions, credential redaction, URL/redirect policy, media bounds, and malicious content retained as untrusted input. |
| Property and fuzz | Arbitrary bounded webhook/interaction input, Unicode/reaction handling, Markdown splitting, ID round trips, receipt reordering, and batch partitioning. |
| Public consumers | Rustdoc examples compile; offline examples run; a minimal external crate builds against packaged archives rather than workspace paths. |
| Macro APIs | Successful and compile-fail consumers; readable diagnostics; renamed dependency paths; expression ownership/evaluation; and behavior equivalent to ordinary builders. |

HTTP/media tests cover missing or dishonest content length, streaming over the byte cap, timeout, cancellation, private addresses, credential-bearing redirects, and configured egress policy. Test provider-origin attachment handles rather than allowing arbitrary model-chosen download URLs. Host custom transports must state and test where egress enforcement occurs.

Fixtures have provenance, provider/API version, scenario metadata, and a sanitization check. Checked-in fixtures contain synthetic identities and no real messages, phone numbers, tokens, or signed credentials. Keep opaque media references and metadata separate from downloaded bytes. Tests must assert behavior and state rather than mirror private implementation details.

Initial measurable gates: at least 95% line coverage for production Rust and at least 95% changed-line coverage, with exclusions limited to generated code and documented platform glue. Every critical signing/isolation/local-dedup/backpressure/ambiguous-send invariant needs positive and negative scenario coverage regardless of percentages. Add branch reporting where the selected tooling supports it; a green coverage number is not a substitute for a missing critical scenario. Run targeted mutation checks for the critical predicates before v0.1.

Use bounded property tests in branch/main CI and longer fuzz/sanitizer runs on trusted scheduled CI. Parser/resource probes run in child processes with wall/CPU/memory/stack/output controls and drained output. A killed or timed-out child is a failure with its actual exit state. Retain minimized regressions and scrubbed artifacts.

Test the pinned compiler, declared MSRV, Linux/macOS/Windows, core without optional integrations, each adapter independently, both adapters together, Socket Mode, and supported HTTP integration features. Core and provider tests require no database. Use deliberate feature slices, not an accidental giant all-features build.

### Live provider suite

Run live checks on trusted main changes affecting a provider, on a schedule, and for every release candidate. Untrusted code and forks do not receive live credentials. A trusted live job is required before releasing provider changes. These are planned repository CI workflows, not automations created by this planning task.

Preflight verifies that the selected test installation has credentials, required scopes, Slack channel membership or approved WhatsApp recipients, business-account subscriptions, expected API version, and reachable webhook URL. Missing prerequisites fail that live job. Report executed scenarios and their evidence; unsupported optional account features are explicit, and required scenarios cannot silently skip.

Slack live scenarios: provider-origin mention and DM; subscribe and follow-up; threaded reply; reaction add/remove and incoming reactions; explicit feedback action and slash command; rich content; attachment upload/download; controlled native stream and terminal cleanup; history pagination; and revocation/missing-scope diagnostics using a designated test installation where safe. Read back messages and metadata to prove the provider stored the expected content. A successful synthetic signature test is not proof that Slack delivered a real webhook.

WhatsApp live scenarios: GET verification; actual recipient-origin inbound webhook; contextual text reply; sent/delivered receipt; incoming/outgoing reaction and clear; button/list response; approved template send; media exchange; and typing/read behavior where provisioned. Separately fixture-test reply-window closure and rejection so CI does not wait a day to prove the boundary. Do not claim a live outside-window test from an inside-window template send.

Use a controlled test recipient/harness for inbound WhatsApp and human interactions; document the operator steps if no automated sender exists. Keep manual evidence explicitly manual, attached to the candidate SHA and scenario. Automatable outbound/receipt checks stay automated. A release requires completed inbound evidence, not a forever-pending manual check.

Only test-owned conversations and opted-in recipients are used. Cap messages, cost, media size, duration, and parallelism. Clean up test-owned Slack artifacts; WhatsApp test messages may remain visible, so avoid sensitive content and record that behavior in the test setup guide. There is no live messaging as part of this planning task.

### Everruns adopter suite

These tests belong to Everruns, using its existing host and disposable database; they do not add a database dependency to Channelkit. Cover inbound event to session/input; scoped identity; normal and explicit communication; own-conversation reactions/edit/upload; stop/approval authorization; partial backfill; host replay after restart; and output without duplicate posting. Include two endpoints for one agent, two installations with colliding IDs, and two server instances.

Use a deterministic agent runner for the required suite. A small model-backed smoke test is separate and cannot make infrastructure/adapter correctness depend on probabilistic model output. Test both an existing Slack binding and a new WhatsApp binding. Published release verification consumes exact registry versions after publication, not a local path override.

## 10 Public documentation and examples

The documentation site ships with v0.1, rather than becoming a later cleanup task. The domain and visual design are selected separately; technical docs can use a simple accessible shell until an approved design exists.

Required guides: Rust quickstart without infrastructure; concepts and routing; typed application data versus optional state hooks; filters and dispatch hooks; Slack setup; WhatsApp setup; feature/limit matrix; reactions and feedback; cards/actions; streaming and cancellation; media; native versus observed history; host-owned persistence and multi-instance boundaries; host embedding; multi-installation credentials; error/retry semantics; security and untrusted input; application HTTP/tunnel recipes; live testing; troubleshooting; API migration notes/changelog; and an Everruns integration recipe.

Every setup guide starts with prerequisites and a deterministic echo. State exactly which credentials/scopes/account setup are required, how to verify a first inbound event and reply, and what common failure codes mean. Keep pricing/account eligibility and provider terms linked to maintained official sources instead of promising universal deployment suitability. The WhatsApp adopter must validate its intended business use against [current platform terms](https://www.whatsapp.com/legal/business-solution-terms) before provisioning a public agent; this does not remove WhatsApp from library coverage.

Required runnable examples:

| Example | Demonstrates | Validation |
| --- | --- | --- |
| `echo` | Same handler across Slack and WhatsApp | Offline simulator on every change; live per provider |
| `threaded-agent` | Mention, subscribe, follow-up, local/native history | Deterministic multi-turn contract plus live Slack |
| `whatsapp-assistant` | Reply window, contextual reply, template choice, receipts | Simulator plus designated live recipient |
| `feedback` | Likes, reaction removal/replacement, explicit feedback | Both-provider contracts and live interactions |
| `interactive-approval` | Card/buttons and application-owned decision policy | Actor, expiry, replay, and stale-action scenarios |
| `streaming-agent` | Shared Rust stream, native Slack, buffered WhatsApp | Cancellation and bounded-output tests plus live proof |
| `media` | Explicit lazy download and bounded upload | HTTP integration and live media |
| `host-state` | Optional subscription/history hooks implemented by an application test double | Hook contract, isolation, error, and reconstruction tests without a database |
| `embedded-adapter` | Host-owned dispatch without `Channels` | Contract tests independent of Everruns |
| `everruns` | Adapter mapping and existing runner/host | Adopter suite and documented candidate consumption |

Keep crate guides inside their published crate and embed them in Rustdoc with `include_str!`. Site content imports those guides and root public articles. API reference links use docs.rs with release versions; the site distinguishes latest released docs from unreleased development docs.

Generate Markdown routes, `/llms.txt`, `/llms-full.txt`, capability tables, and skill discovery from canonical content. `skills/channelkit/SKILL.md` teaches installing the crate, selecting Slack/WhatsApp, writing a bot, handling unsupported capabilities, using receipts safely, and running offline/live tests. References cover Rust, each provider, embedding, operations, and troubleshooting. Skill instructions must not recommend excluded channels.

Docs CI compiles snippets, runs offline examples, checks links/anchors and version pins, verifies packaged guide inclusion, builds the site, and compares generated agent surfaces and skill archive manifests/digests. Provider-supported statuses are generated from the same capability inventory that drives conformance tests. Public links must work on GitHub as well as the site and docs.rs.

## 11 Release process

Adopt Bashkit's sequence: **prepare → verify publish readiness → merge with green CI → publish → verify public artifacts**.

1. Define pre-1.0 compatibility: breaking changes require a minor bump and migration guide; compatible fixes use patch bumps. Public identifier/event-value changes need compatibility fixtures and host migration guidance. There are no database schemas or migrations to ship. Keep package versions synchronized initially.
2. Prepare changelog, manifests, lockfiles, dependency requirements, capability inventory, examples, docs/skills, and migration notes in one release change with a Conventional Commit message such as `chore(release): prepare v0.1.0`.
3. Run formatting/lints, contract/integration/security suites, coverage, examples, docs, package checks, both live suites, and the adopter candidate suite for the exact candidate revision.
4. Before the first multi-crate release, test dependency-order packaging in a temporary local registry or equivalent staged package harness. Ordinary `cargo publish --dry-run` cannot fully resolve a sibling version that is not published yet. Do not hide that failure or mistake workspace compilation for package verification.
5. Review the release diff, pass required checks, and merge directly to main. Wait for required main CI to pass before tagging or publishing. Tag only an immutable release commit reachable from main; validate the tag, manifest versions, and workflow source revision. Pin build inputs and workflow actions, minimize job permissions, and keep build/test steps separate from publication credentials.
6. Publish in dependency order: optional `channelkit-macros` first if adopted, then `channelkit`, then provider packages that depend on it. Wait for registry availability at each dependency edge. Publish the release notes and deploy released docs/skill artifacts tied to that commit. Use trusted publishing where verified available, otherwise narrowly scoped publishing credentials.
7. Install exact published versions into clean consumer examples, build Rustdoc from the packaged crates, run offline scenarios and the designated live smoke, and verify public docs and skill manifests. Record registry versions, source commit, checksums, tested provider API versions, and scenario evidence.
8. Verify Everruns consumption against registry artifacts. A published library and an Everruns deployment are separate outcomes; only claim adopter deployment after its own merged/deployed revision and live proof.

Never declare a release complete based solely on a tag, merge, CI result, or upload response. For partial publication, inspect actual registry state and retry only unpublished artifacts from the same validated source when safe. Do not mutate a published version; release a patch for code/packaging defects. Document yanking and hotfix handling.

## 12 Implementation milestones

Each milestone is several small, reviewed changes merged directly to main with Conventional Commit messages. Provider tests and docs land with behavior, not in a final testing phase. Both providers are mandatory at the first public release.

| Milestone | Work | Exit condition |
| --- | --- | --- |
| 0. Contracts and repository | Confirm names/dependencies/license/MSRV; record reference semantics and channel policy; bootstrap workspace, guidance, knowledge, scripts, CI and fixture inventory; prepare dedicated live account requirements. | Policy checks and offline bootstrap run; architecture enforces the library-only/no-database boundary and covers coordinator/direct-adapter semantics and capabilities. |
| 1. Channels semantics | Objects, structured IDs, adapter/state-hook contracts, subscriptions, deterministic routing, bounded memory state/dispatch, reactions/actions, errors, fake adapter, macro prototypes, and real consumer examples. | Echo/mention/subscription/feedback examples pass without providers, Everruns, a database, or a service; macros match builder behavior and have compile-fail coverage. |
| 2. Slack baseline | Verified webhooks/interactivity, normalization, thread/history, posting/rendering, reactions, media, manifest/installation resolver, streaming/agent controls, optional Socket Mode. | Shared conformance, negative/security scenarios, and declared live Slack capabilities pass; complete setup/troubleshooting docs exist. |
| 3. WhatsApp baseline | Verified batch intake, identity aliases, contextual replies, media, reactions, actions, templates/window checks, statuses and typing/read operations. | Same public handler model passes; required live inbound/reply/reaction/template/media evidence is complete; limitations are explicit. |
| 4. Library hardening | Host-hook conformance, bounds/backpressure, cancellation, partial/unknown delivery results, injectable transport, and acceptance/dispatch integration contracts. | Library works without infrastructure; failures and capacity limits are explicit; host acceptance is not confused with library durability. |
| 5. Everruns adoption | Map adapters into existing host, extract shared provider code, preserve action/credential seam, close adopter intake gap, add WhatsApp, compare regression scenarios. | Existing Slack behavior and new WhatsApp behavior pass in a disposable adopter stack; the in-process library API still works independently without infrastructure. |
| 6. Public v0.1 | Complete examples/site/skills, package consumer checks, coverage/mutation/fuzz gates, release automation, both live suites and adopter candidate evidence. | Actual registry artifacts install, docs/skills are public and verified, and the release evidence names every required scenario. |

Dependency order: milestone 1 precedes provider work; library hardening proceeds as adapter and hook contracts settle. Milestone 5 can start after the Slack baseline, but completes only after WhatsApp and host-integration contracts are ready. Docs and examples progress throughout all milestones. No estimate is useful until the API/prototype and live-account readiness are established.

## 13 Decisions to settle before implementation

Use these defaults unless repository bootstrap disproves them:

- Product and repository name: Channelkit; check crates.io package availability and choose the public docs domain.
- Primary semantics: Chat SDK's thread/subscription/event model, with AgentChat's single-message-handler convenience.
- Public coordinator name: `Channels`, configured through `Channels::builder()` and `ChannelsBuilder`.
- Shared data and coordination: `.data(app_data)` for application services; optional `.state(state_provider)` hooks for subscriptions and small coordination values, with bounded memory defaults. Filtered handlers consume the first match within the selected event route.
- Macro ergonomics: `channels!` for registration and `card!` for structured content; prototype an optional typed-actions derive. Ordinary Rust APIs remain complete and equivalent.
- Contribution workflow: no accepted pull requests during initial development; direct merges to main with Conventional Commits. Open public code contributions only after an explicit stability decision.
- Runtime: async Tokio for supported production hosts; no promise of WASM/no-std support in v0.1.
- Provider architecture: independent adapter crates; typed approved provider identities; explicit capabilities and honest failures.
- Infrastructure: no database, database backend/driver, migrations, hosted service, durable queue, or recovery worker. Persistence and distributed coordination belong to the host application.
- Messaging: same provider code path for coordinator and direct-adapter use; provider acceptance separated from delivered/read; no durable-acceptance or exactly-once external-send claim.
- Agent integration: runner-neutral callback/stream and typed scoped actions; no mandatory LLM SDK or MCP server.
- WhatsApp baseline: Business Cloud API, pinned tested Graph version, explicit templates and recipient setup. Verify current official API behavior where Meta pages are inaccessible before locking version-dependent contracts.
- Adopter: Everruns maps to Channelkit; Channelkit never imports Everruns or exposes its session/turn vocabulary.
- Release: no Slack-only v0.1, no unexecuted required live scenarios, no unsupported/excluded channel promises.

## 14 Research provenance

Local source baselines were clean during inspection: Bashkit `272054df93eaa783b131009ae22e36076acfeb7a` and Everruns `4fa77518fd3ae9d6a3a736c5c94589825912346d`. Remote reference source was read at AgentChat `fb892cb8945af17b2e6dbe7aa1563daeb15cfcad` and Vercel Chat `1e7a61e69edfe8a922fe4064eb2b6fccac3d06ca`. Their live documentation can change independently of those commits.

Additional reference contracts: [AgentChat models](https://github.com/BerriAI/agentchat/blob/fb892cb8945af17b2e6dbe7aa1563daeb15cfcad/src/agentchat/models.py), [optional channel capabilities](https://github.com/BerriAI/agentchat/blob/fb892cb8945af17b2e6dbe7aa1563daeb15cfcad/src/agentchat/channels/base.py), [Chat SDK state](https://chat-sdk.dev/docs/state-adapters), [Chat SDK Slack](https://chat-sdk.dev/adapters/official/slack), and [Bashkit knowledge contract](https://github.com/everruns/bashkit/blob/272054df93eaa783b131009ae22e36076acfeb7a/knowledge/knowledge-contract.md).

Additional API-shape research covered Slack Bolt's official acknowledgement/middleware/context docs, Slack Morphism's README and Axum example, Poise 0.7.1 documentation, PyWa's current handler/filter/update documentation, and Axum's shared-state documentation. Links in the comparison and README credit these influences. Confirm exact dependency/API versions again before implementing an integration.

Several Meta developer documentation pages returned rate-limit responses during research. The plan's WhatsApp details are grounded in the pinned reference adapter source, its live guide, and Meta's official API collection; provider-version-specific limits, identity changes, and account eligibility remain implementation verification tasks. No live messages, credentials, deployments, provider account changes, or implementation tests were performed for this plan.
