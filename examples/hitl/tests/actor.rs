use channelkit::{
    Adapter, Content, Event, EventKind, MessageRef, Provider, Receipt, WebhookRequest, async_trait,
};
use channelkit_hitl::{
    DecisionOutcome, Phase, Snapshot, accept_decision, accept_message, advance, fixtures,
    store::Store,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "channelkit-hitl-test-{}-{}-{}",
            std::process::id(),
            fixtures::now(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn sends(&self) -> usize {
        std::fs::read_to_string(self.0.join("provider.jsonl"))
            .unwrap_or_default()
            .lines()
            .count()
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn start(directory: &Directory, provider: Provider) -> (Store, Arc<dyn Adapter>, Snapshot) {
    let store = Store::open(&directory.0).unwrap();
    let adapter = fixtures::adapter(provider, &directory.0, false).unwrap();
    let ingress = adapter
        .receive(&fixtures::message(provider).unwrap())
        .unwrap();
    let state = accept_message(
        &store,
        ingress.events[0].clone(),
        fixtures::allowed_actor(provider).unwrap(),
        fixtures::now() + 172800,
    )
    .unwrap();
    (store, adapter, state)
}
fn action(adapter: &dyn Adapter, snapshot: &Snapshot, approve: bool) -> Event {
    adapter
        .receive(&fixtures::decision(snapshot, approve, &snapshot.allowed_actor).unwrap())
        .unwrap()
        .events[0]
        .clone()
}

#[tokio::test]
async fn draft_wait_and_consumed_decision_survive_reopening_for_both_providers() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let directory = Directory::new();
        let (store, adapter, initial) = start(&directory, provider);
        assert_eq!(directory.sends(), 0); // Acceptance is checkpointed before any output.
        let state = advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        assert_eq!(state.phase, Phase::Waiting);
        assert!(state.draft.is_some());
        assert_eq!(directory.sends(), 1);
        assert_eq!(
            accept_message(
                &store,
                initial.input,
                &initial.allowed_actor,
                initial.expires_at
            )
            .unwrap()
            .phase,
            Phase::Waiting
        );
        drop(store);

        let store = Store::open(&directory.0).unwrap();
        assert_eq!(
            advance(&store, adapter.as_ref(), fixtures::now())
                .await
                .unwrap()
                .phase,
            Phase::Waiting
        );
        let decision = action(adapter.as_ref(), &state, true);
        assert_eq!(
            accept_decision(&store, decision.clone(), fixtures::now()).unwrap(),
            DecisionOutcome::Accepted
        );
        assert_eq!(directory.sends(), 1);
        drop(store); // Recover after the decision commit, before the continuation.

        let store = Store::open(&directory.0).unwrap();
        let result = advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        assert_eq!(result.phase, Phase::Complete);
        assert_eq!(result.draft, state.draft);
        assert_eq!(result.decision, Some(decision.clone()));
        assert_eq!(directory.sends(), 2);
        assert_eq!(
            accept_decision(&store, decision, fixtures::now()).unwrap(),
            DecisionOutcome::AlreadyResolved
        );
        assert_eq!(
            accept_decision(
                &store,
                action(adapter.as_ref(), &state, false),
                fixtures::now()
            )
            .unwrap(),
            DecisionOutcome::AlreadyResolved
        );
        advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        assert_eq!(directory.sends(), 2);

        let wire = std::fs::read_to_string(directory.0.join("provider.jsonl")).unwrap();
        assert!(!wire.contains("synthetic-token"));
        assert!(!wire.contains("authorization"));
        if provider == Provider::Whatsapp {
            let lines: Vec<serde_json::Value> = wire
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert_eq!(
                lines[1]["payload"]["context"]["message_id"],
                result.source.reference.id
            );
            assert_eq!(lines[1]["payload"]["text"]["body"], result.draft.unwrap());
        }
    }
}

#[tokio::test]
async fn only_the_bound_actor_card_conversation_and_action_can_resolve() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let directory = Directory::new();
        let (store, adapter, _) = start(&directory, provider);
        let state = advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        let valid = action(adapter.as_ref(), &state, true);
        for field in [
            "actor",
            "bot",
            "message",
            "installation",
            "channel",
            "provider",
            "thread",
            "action",
        ] {
            let mut event = valid.clone();
            let EventKind::Action(action) = &mut event.kind else {
                unreachable!()
            };
            match field {
                "actor" => action.actor.id = "unapproved-person".into(),
                "bot" => action.actor.is_bot = true,
                "message" => action.message_id = None,
                "installation" => action.conversation.installation = "another-installation".into(),
                "channel" => action.conversation.channel = "another-channel".into(),
                "provider" => {
                    action.conversation.provider = if provider == Provider::Slack {
                        Provider::Whatsapp
                    } else {
                        Provider::Slack
                    }
                }
                "thread" => action.conversation.thread = Some("another-thread".into()),
                "action" => action.id = "approve:another-request".into(),
                _ => unreachable!(),
            }
            assert_eq!(
                accept_decision(&store, event, fixtures::now()).unwrap(),
                DecisionOutcome::Ignored,
                "{field}"
            );
            assert_eq!(store.load().unwrap().unwrap().phase, Phase::Waiting);
        }
        assert_eq!(directory.sends(), 1);
    }
}

#[tokio::test]
async fn denied_work_does_not_share_the_draft() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let directory = Directory::new();
        let (store, adapter, _) = start(&directory, provider);
        let state = advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        accept_decision(
            &store,
            action(adapter.as_ref(), &state, false),
            fixtures::now(),
        )
        .unwrap();
        advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap();
        let wire = std::fs::read_to_string(directory.0.join("provider.jsonl")).unwrap();
        assert!(wire.contains("Denied."));
        assert!(!wire.contains(state.draft.as_ref().unwrap()));
    }
}

#[tokio::test]
async fn expiry_is_persisted_without_sending_or_accepting_a_late_click() {
    let directory = Directory::new();
    let (store, adapter, _) = start(&directory, Provider::Slack);
    let state = advance(&store, adapter.as_ref(), fixtures::now())
        .await
        .unwrap();
    assert_eq!(
        accept_decision(
            &store,
            action(adapter.as_ref(), &state, true),
            state.expires_at
        )
        .unwrap(),
        DecisionOutcome::Expired
    );
    assert_eq!(store.load().unwrap().unwrap().phase, Phase::Expired);
    assert_eq!(
        advance(&store, adapter.as_ref(), state.expires_at + 1)
            .await
            .unwrap()
            .phase,
        Phase::Expired
    );
    assert_eq!(directory.sends(), 1);
}

#[tokio::test]
async fn an_expired_accepted_request_does_not_start_agent_work_or_post_a_card() {
    let directory = Directory::new();
    let (store, adapter, state) = start(&directory, Provider::Slack);
    let result = advance(&store, adapter.as_ref(), state.expires_at)
        .await
        .unwrap();
    assert_eq!(result.phase, Phase::Expired);
    assert!(result.draft.is_none());
    assert_eq!(directory.sends(), 0);
}

#[tokio::test]
async fn waiting_actor_can_expire_without_an_incoming_decision() {
    let directory = Directory::new();
    let (store, adapter, _) = start(&directory, Provider::Slack);
    let state = advance(&store, adapter.as_ref(), fixtures::now())
        .await
        .unwrap();
    assert_eq!(
        advance(&store, adapter.as_ref(), state.expires_at)
            .await
            .unwrap()
            .phase,
        Phase::Expired
    );
    assert_eq!(directory.sends(), 1);
}

#[tokio::test]
async fn whatsapp_closed_window_preserves_the_decision_for_explicit_host_policy() {
    let directory = Directory::new();
    let (store, adapter, _) = start(&directory, Provider::Whatsapp);
    let state = advance(&store, adapter.as_ref(), fixtures::now())
        .await
        .unwrap();
    accept_decision(
        &store,
        action(adapter.as_ref(), &state, true),
        fixtures::now(),
    )
    .unwrap();
    let error = advance(
        &store,
        adapter.as_ref(),
        state.source.timestamp.unwrap() + 86401,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<channelkit::Error>(),
        Some(channelkit::Error::ReplyWindowClosed)
    ));
    assert_eq!(store.load().unwrap().unwrap().phase, Phase::Approved);
    assert_eq!(directory.sends(), 1);
}

#[test]
fn signing_failures_are_rejected_before_host_acceptance() {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let directory = Directory::new();
        let adapter = fixtures::adapter(provider, &directory.0, false).unwrap();
        let mut request = fixtures::message(provider).unwrap();
        request.body.push(b' ');
        assert!(matches!(
            adapter.receive(&request),
            Err(channelkit::Error::Authentication)
        ));
        assert!(!directory.0.join("actor.json").exists());
        assert_eq!(directory.sends(), 0);
    }
}

#[test]
fn checkpoint_ownership_schema_and_size_are_enforced() {
    let directory = Directory::new();
    let (store, _, _) = start(&directory, Provider::Slack);
    assert!(Store::open(&directory.0).is_err());
    let checkpoint = directory.0.join("actor.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&checkpoint).unwrap()).unwrap();
    value["schema"] = 2.into();
    std::fs::write(&checkpoint, value.to_string()).unwrap();
    assert!(store.load().is_err());
    std::fs::write(&checkpoint, vec![b' '; 65537]).unwrap();
    assert!(store.load().is_err());
}

struct PartialAdapter {
    inner: Arc<dyn Adapter>,
    confirmed: MessageRef,
}
#[async_trait]
impl Adapter for PartialAdapter {
    fn provider(&self) -> Provider {
        self.inner.provider()
    }
    fn installation(&self) -> &str {
        self.inner.installation()
    }
    fn capabilities(&self) -> channelkit::Capabilities {
        self.inner.capabilities()
    }
    fn receive(&self, request: &WebhookRequest) -> channelkit::Result<channelkit::Ingress> {
        self.inner.receive(request)
    }
    async fn post(
        &self,
        _: &channelkit::ConversationKey,
        _: Content,
    ) -> channelkit::Result<Receipt> {
        Err(channelkit::Error::PartialDelivery {
            confirmed: vec![self.confirmed.clone()],
            source: Box::new(channelkit::Error::DeliveryUnknown),
        })
    }
    async fn react(&self, _: &MessageRef, _: Option<&str>) -> channelkit::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn partial_receipts_are_preserved_and_interrupted_intent_is_never_retried() {
    let directory = Directory::new();
    let (store, adapter, initial) = start(&directory, Provider::Slack);
    let confirmed = MessageRef {
        conversation: initial.source.reference.conversation,
        id: "partial.card".into(),
    };
    let partial = PartialAdapter {
        inner: adapter.clone(),
        confirmed: confirmed.clone(),
    };
    assert!(advance(&store, &partial, fixtures::now()).await.is_err());
    let snapshot = store.load().unwrap().unwrap();
    assert_eq!(snapshot.phase, Phase::SendingApproval);
    assert_eq!(snapshot.confirmed_on_failure, vec![confirmed]);
    assert!(
        advance(&store, adapter.as_ref(), fixtures::now())
            .await
            .unwrap_err()
            .to_string()
            .contains("reconcile")
    );
    assert_eq!(directory.sends(), 0);
}
