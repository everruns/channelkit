use channelkit::Provider;
use channelkit_hitl::{Result, accept_decision, accept_message, advance, fixtures, store::Store};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("demo") {
        return demo();
    }
    let directory = args.get(1).map(PathBuf::from).ok_or(
        "usage: channelkit-hitl demo | start DIR slack|whatsapp | decide DIR approve|deny [ACTOR] | resume DIR | show DIR"
    )?;
    let store = Store::open(&directory)?;
    match args.first().map(String::as_str) {
        Some("start") => {
            let provider = match args.get(2).map(String::as_str) {
                Some("slack") => Provider::Slack,
                Some("whatsapp") => Provider::Whatsapp,
                _ => return Err("choose slack or whatsapp".into()),
            };
            let adapter = fixtures::adapter(provider, &directory, crash_after_send())?;
            let ingress = adapter.receive(&fixtures::message(provider)?)?;
            let event = ingress
                .events
                .into_iter()
                .next()
                .ok_or("message fixture produced no event")?;
            accept_message(
                &store,
                event,
                fixtures::allowed_actor(provider)?,
                fixtures::now() + 48 * 60 * 60,
            )?;
            println!(
                "Signed synthetic input accepted and checkpointed; host can acknowledge HTTP {}",
                ingress.response.status
            );
            let state = advance(&store, adapter.as_ref(), fixtures::now()).await?;
            println!(
                "{}: draft persisted, approval card accepted, actor {:?}; process exits",
                provider.as_str(),
                state.phase
            );
        }
        Some("decide") => {
            let state = store.load()?.ok_or("start first")?;
            if state.approval.is_none() {
                return Err(
                    "approval card receipt unavailable; reconcile sending intent first".into(),
                );
            }
            let approve = match args.get(2).map(String::as_str) {
                Some("approve") => true,
                Some("deny") => false,
                _ => return Err("choose approve or deny".into()),
            };
            let actor = args
                .get(3)
                .map(String::as_str)
                .unwrap_or(&state.allowed_actor);
            let adapter = fixtures::adapter(
                state.source.reference.conversation.provider,
                &directory,
                false,
            )?;
            let ingress = adapter.receive(&fixtures::decision(&state, approve, actor)?)?;
            let event = ingress
                .events
                .into_iter()
                .next()
                .ok_or("action fixture produced no event")?;
            let outcome = accept_decision(&store, event, fixtures::now())?;
            println!(
                "Signed synthetic decision: {outcome:?}; host can acknowledge HTTP {}",
                ingress.response.status
            );
        }
        Some("resume") => {
            let state = store.load()?.ok_or("start first")?;
            let adapter = fixtures::adapter(
                state.source.reference.conversation.provider,
                &directory,
                crash_after_send(),
            )?;
            let state = advance(&store, adapter.as_ref(), fixtures::now()).await?;
            println!(
                "Actor {:?}; reply receipt persisted: {}",
                state.phase,
                state.reply.is_some()
            );
        }
        Some("show") => {
            let state = store.load()?.ok_or("start first")?;
            println!(
                "Actor {:?}; deadline {}; decision persisted: {}; reply persisted: {}",
                state.phase,
                state.expires_at,
                state.decision.is_some(),
                state.reply.is_some()
            );
        }
        _ => return Err("unknown command".into()),
    }
    Ok(())
}

fn crash_after_send() -> bool {
    std::env::var("CHANNELKIT_HITL_CRASH_AFTER_SEND").as_deref() == Ok("1")
}

fn demo() -> Result<()> {
    let root = std::env::temp_dir().join(format!(
        "channelkit-hitl-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    for provider in ["slack", "whatsapp"] {
        let directory = root.join(provider);
        child(&directory, &["start", provider])?;
        child(&directory, &["show"])?;
        child(&directory, &["decide", "approve"])?;
        child(&directory, &["resume"])?;
        child(&directory, &["decide", "deny"])?;
        child(&directory, &["resume"])?;
        let sends = std::fs::read_to_string(directory.join("provider.jsonl"))?
            .lines()
            .count();
        if sends != 2 {
            return Err("expected one simulated approval card and one final reply".into());
        }
        println!(
            "{provider}: separate-process HITL and duplicate-decision protection PASS (2 simulated sends)"
        );
    }
    println!("Offline checkpoints: {}", root.display());
    println!(
        "Synthetic signed input and simulated provider acceptance; no live-provider or Everruns integration claim."
    );
    Ok(())
}

fn child(directory: &Path, command: &[&str]) -> Result<()> {
    let mut child = Command::new(std::env::current_exe()?);
    child.arg(command[0]).arg(directory).args(&command[1..]);
    // The ordinary demo cannot inherit a crash-injection setting accidentally.
    child.env_remove("CHANNELKIT_HITL_CRASH_AFTER_SEND");
    if !child.status()?.success() {
        return Err("demo child failed".into());
    }
    Ok(())
}
