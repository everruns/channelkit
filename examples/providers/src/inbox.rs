//! Route two summaries, then fetch only the body needed for the billing queue.
use channelkit::{
    Error, Result, async_trait,
    http::{Request, Response, Transport},
};
use channelkit_agentmail::{AgentMail, recipient_tag};
use serde_json::json;
use std::sync::Arc;

const INBOX: &str = "help@example.com";

pub async fn demo() -> Result<()> {
    let client = AgentMail::new("synthetic".into(), INBOX.into(), Arc::new(Inbox))?;
    let page = client.list_received("2026-01-01T00:00:00Z", None).await?;
    let mut reads = 0;
    for preview in &page.messages {
        // A tag selects a queue. It never grants the sender permission to act.
        if preview
            .to
            .iter()
            .any(|to| recipient_tag(INBOX, to) == Some("billing"))
        {
            let full = client.get_message(&preview.message_id).await?;
            if full.thread_id != preview.thread_id {
                return Err(Error::Scope);
            }
            reads += 1;
            println!(
                "AgentMail → billing → {}",
                full.text.ok_or(Error::InvalidResponse)?
            );
        }
    }
    assert_eq!((page.messages.len(), reads), (2, 1));
    println!("Two simulated previews, one full read.");
    Ok(())
}

struct Inbox;

#[async_trait]
impl Transport for Inbox {
    async fn execute(&self, request: Request) -> Result<Response> {
        let summary = json!({"inbox_id": INBOX, "thread_id":"invoice", "message_id":"m1",
            "to":["help+billing@example.com"], "preview":"Invoice query"});
        let path = request.url.split('?').next().unwrap_or_default();
        let body = if request.method != "GET" {
            return Err(Error::Unsupported("read-only demo"));
        } else if path.ends_with("/messages") {
            json!({"messages":[summary, {"inbox_id": INBOX, "thread_id":"help",
                "message_id":"m2", "to":[INBOX], "preview":"How do I get started?"}]})
        } else if path.ends_with("/messages/m1") {
            let mut full = summary;
            full["text"] = json!("Can I get a copy of invoice 42?");
            full
        } else {
            return Err(Error::Scope);
        };
        Ok(Response {
            status: 200,
            headers: Default::default(),
            body: body.to_string().into_bytes(),
        })
    }
}
