//! A small host-owned actor using only public Channelkit APIs.
pub mod fixtures;
pub mod store;

use channelkit::{
    Adapter, Button, Card, Content, Event, EventKind, Message, MessageRef, Provider, Receipt,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
/// Persistence belongs to the consuming example. Stores retain single-writer ownership.
pub trait Checkpoint: Send + Sync {
    fn load(&self) -> Result<Option<Snapshot>>;
    fn save(&self, snapshot: &Snapshot) -> Result<()>;
}
impl Checkpoint for store::Store {
    fn load(&self) -> Result<Option<Snapshot>> {
        store::Store::load(self)
    }
    fn save(&self, snapshot: &Snapshot) -> Result<()> {
        store::Store::save(self, snapshot)
    }
}

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Drafting,
    Ready,
    SendingApproval,
    Waiting,
    Approved,
    Denied,
    SendingReply,
    Complete,
    Expired,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema: u8,
    pub input: Event,
    pub source: Message,
    pub approval_id: String,
    pub allowed_actor: String,
    pub expires_at: u64,
    pub phase: Phase,
    pub draft: Option<String>,
    pub approval: Option<Receipt>,
    pub decision: Option<Event>,
    pub reply: Option<Receipt>,
    pub confirmed_on_failure: Vec<MessageRef>,
}
impl Snapshot {
    pub fn validate(&self) -> Result<()> {
        if self.schema != 1 || self.allowed_actor.is_empty() || self.approval_id.is_empty() {
            return Err("invalid actor checkpoint".into());
        }
        if !matches!(&self.input.kind, EventKind::Message(message) if message == &self.source) {
            return Err("checkpoint source does not match accepted event".into());
        }
        self.source.reference.conversation.validate()?;
        for receipt in [&self.approval, &self.reply].into_iter().flatten() {
            if receipt.messages.is_empty()
                || receipt
                    .messages
                    .iter()
                    .any(|reference| reference.conversation != self.source.reference.conversation)
            {
                return Err("checkpoint receipt does not match conversation".into());
            }
        }
        if matches!(
            self.phase,
            Phase::Waiting
                | Phase::Approved
                | Phase::Denied
                | Phase::SendingReply
                | Phase::Complete
        ) && self.approval.is_none()
        {
            return Err("checkpoint approval receipt missing".into());
        }
        if matches!(
            self.phase,
            Phase::Approved | Phase::Denied | Phase::SendingReply | Phase::Complete
        ) && self.decision.is_none()
        {
            return Err("checkpoint decision missing".into());
        }
        if self.phase == Phase::Complete && self.reply.is_none() {
            return Err("checkpoint reply receipt missing".into());
        }
        Ok(())
    }

    pub fn action_id(&self, approve: bool) -> String {
        format!(
            "{}:{}",
            if approve { "approve" } else { "deny" },
            self.approval_id
        )
    }
}

/// Persist a verified event before the host acknowledges its webhook.
pub fn accept_message(
    store: &dyn Checkpoint,
    event: Event,
    allowed_actor: &str,
    expires_at: u64,
) -> Result<Snapshot> {
    if let Some(existing) = store.load()? {
        if existing.input == event {
            return Ok(existing);
        }
        return Err("this example directory already owns another request".into());
    }
    let EventKind::Message(source) = &event.kind else {
        return Err("expected a normalized message".into());
    };
    if source.author.is_bot {
        return Err("bot messages cannot start an approval".into());
    }
    let snapshot = Snapshot {
        schema: 1,
        source: source.clone(),
        approval_id: hex::encode(Sha256::digest(serde_json::to_vec(&event)?)),
        input: event,
        allowed_actor: allowed_actor.into(),
        expires_at,
        phase: Phase::Drafting,
        draft: None,
        approval: None,
        decision: None,
        reply: None,
        confirmed_on_failure: vec![],
    };
    store.save(&snapshot)?;
    Ok(snapshot)
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecisionOutcome {
    Accepted,
    Ignored,
    Expired,
    AlreadyResolved,
}

/// The host binds an action to the pending request, card, installation and actor.
pub fn accept_decision(store: &dyn Checkpoint, event: Event, now: u64) -> Result<DecisionOutcome> {
    let mut snapshot = store.load()?.ok_or("start the example first")?;
    if snapshot.phase != Phase::Waiting {
        return Ok(DecisionOutcome::AlreadyResolved);
    }
    if now >= snapshot.expires_at {
        snapshot.phase = Phase::Expired;
        store.save(&snapshot)?;
        return Ok(DecisionOutcome::Expired);
    }
    let EventKind::Action(action) = &event.kind else {
        return Ok(DecisionOutcome::Ignored);
    };
    let card = &snapshot
        .approval
        .as_ref()
        .ok_or("approval receipt missing")?
        .messages[0];
    if action.conversation != card.conversation
        || action.message_id.as_deref() != Some(&card.id)
        || action.actor.id != snapshot.allowed_actor
        || action.actor.is_bot
    {
        return Ok(DecisionOutcome::Ignored);
    }
    snapshot.phase = if action.id == snapshot.action_id(true) {
        Phase::Approved
    } else if action.id == snapshot.action_id(false) {
        Phase::Denied
    } else {
        return Ok(DecisionOutcome::Ignored);
    };
    snapshot.decision = Some(event);
    store.save(&snapshot)?;
    Ok(DecisionOutcome::Accepted)
}

/// A turn finishes while Waiting. A later process resumes from the checkpoint.
pub async fn advance(store: &dyn Checkpoint, adapter: &dyn Adapter, now: u64) -> Result<Snapshot> {
    let mut snapshot = store.load()?.ok_or("start the example first")?;
    adapter.check_scope(&snapshot.source.reference.conversation)?;
    if matches!(snapshot.phase, Phase::SendingApproval | Phase::SendingReply) {
        return Err(
            "send acceptance may be unknown: reconcile the persisted intent before continuing"
                .into(),
        );
    }
    if matches!(
        snapshot.phase,
        Phase::Drafting | Phase::Ready | Phase::Waiting
    ) && now >= snapshot.expires_at
    {
        snapshot.phase = Phase::Expired;
        store.save(&snapshot)?;
        return Ok(snapshot);
    }
    if snapshot.phase == Phase::Drafting {
        // Pure stand-in for application-owned agent work; its result survives the wait.
        snapshot.draft = Some(format!("Prepared update for: {}", snapshot.source.text));
        snapshot.phase = Phase::Ready;
        store.save(&snapshot)?;
    }
    if snapshot.phase == Phase::Ready {
        check_reply_window(&snapshot.source, now)?;
        let card = Card::new(
            "Share the prepared update?",
            "The draft is saved. An authorized person can approve or deny sharing it.",
            vec![
                Button::new(snapshot.action_id(true), "Approve"),
                Button::new(snapshot.action_id(false), "Deny"),
            ],
        )?;
        snapshot.phase = Phase::SendingApproval;
        store.save(&snapshot)?;
        match adapter.reply(&snapshot.source, Content::Card(card)).await {
            Ok(receipt) => snapshot.approval = Some(receipt),
            Err(error) => return save_send_failure(store, &mut snapshot, error),
        }
        snapshot.phase = Phase::Waiting;
        store.save(&snapshot)?;
    }
    if matches!(snapshot.phase, Phase::Approved | Phase::Denied) {
        check_reply_window(&snapshot.source, now)?;
        let text = if snapshot.phase == Phase::Approved {
            snapshot.draft.clone().ok_or("prepared draft missing")?
        } else {
            "Denied. The prepared update was not shared.".into()
        };
        snapshot.phase = Phase::SendingReply;
        store.save(&snapshot)?;
        match adapter.reply(&snapshot.source, Content::Text(text)).await {
            Ok(receipt) => snapshot.reply = Some(receipt),
            Err(error) => return save_send_failure(store, &mut snapshot, error),
        }
        snapshot.phase = Phase::Complete;
        store.save(&snapshot)?;
    }
    Ok(snapshot)
}

fn check_reply_window(source: &Message, now: u64) -> Result<()> {
    if source.reference.conversation.provider == Provider::Whatsapp {
        channelkit_whatsapp::WhatsApp::check_reply_window(
            source
                .timestamp
                .ok_or(channelkit::Error::ReplyWindowClosed)?,
            now,
        )?;
    }
    Ok(())
}

fn save_send_failure(
    store: &dyn Checkpoint,
    snapshot: &mut Snapshot,
    error: channelkit::Error,
) -> Result<Snapshot> {
    if let channelkit::Error::PartialDelivery { confirmed, .. } = &error {
        snapshot.confirmed_on_failure = confirmed.clone();
        store.save(snapshot)?;
    }
    Err(error.into())
}
