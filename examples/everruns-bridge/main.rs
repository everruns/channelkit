//! Disposable adopter check; Everruns remains a consumer, never a library dependency.
use channelkit::{ConversationKey, Event, EventKind, Message, MessageRef, Provider, User};
use everruns_contracts::runtime::channel::{ExternalActor, InboundAttachment, InboundChannelEvent};
use serde_json::json;
use std::collections::HashMap;

fn into_host(event: Event) -> InboundChannelEvent {
    let EventKind::Message(message) = event.kind else { panic!("fixture must be a message") };
    let key = &message.reference.conversation;
    let routing_metadata = HashMap::from([
        ("channel_id".into(), key.channel.clone()),
        ("installation_id".into(), key.installation.clone()),
    ]);
    // Protected media is resolved through the provider adapter and host egress/storage,
    // not by placing credentials or invented URLs in model-visible metadata.
    assert!(message.attachments.is_empty(), "download attachment fixture before mapping");
    let attachments: Vec<InboundAttachment> = vec![];
    InboundChannelEvent {
        actor: ExternalActor { actor_id: message.author.id, actor_name: message.author.display_name,
            source: key.provider.as_str().into(), metadata: Some(routing_metadata.clone()) },
        text: message.text, attachments,
        // Structural serialization is unambiguous even when identifiers contain ':' or '/'.
        dedup_key: serde_json::to_string(&(key, &event.id)).unwrap(),
        thread_ref: key.thread.clone(), routing_metadata,
        message_metadata: serde_json::Map::from_iter([
            ("channelkit_message_id".into(), json!(message.reference.id)),
            ("channelkit_conversation".into(), json!(key)),
        ]),
    }
}
fn main() -> channelkit::Result<()> {
    for provider in [Provider::Slack, Provider::Whatsapp] {
        let key = ConversationKey::new(provider, "test-installation", "test-channel", if provider == Provider::Slack { Some("test-thread".into()) } else { None })?;
        let event = Event { id: "test-event".into(), kind: EventKind::Message(Message {
            reference: MessageRef { conversation: key, id: "test-message".into() },
            author: User { id: "test-user".into(), display_name: Some("Alice".into()), is_bot: false },
            text: "host keeps its existing runtime".into(), attachments: vec![],
            direct: false, mentioned: true, reply_to: None, timestamp: Some(1),
        }) };
        let host = into_host(event);
        assert_eq!(host.actor.source, provider.as_str());
        assert_eq!(host.actor.display_label(), "Alice");
        assert_eq!(host.thread_ref.is_some(), provider == Provider::Slack);
        assert_eq!(host.message_metadata["channelkit_message_id"], "test-message");
        println!("{}: Everruns contract mapping PASS", provider.as_str());
    }
    Ok(())
}
