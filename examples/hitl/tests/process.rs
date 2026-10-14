use channelkit_hitl::{Phase, fixtures, store::Store};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "channelkit-hitl-process-{}-{}-{}",
            std::process::id(),
            fixtures::now(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn phase(&self) -> Phase {
        Store::open(&self.0).unwrap().load().unwrap().unwrap().phase
    }
    fn sends(&self) -> usize {
        std::fs::read_to_string(self.0.join("provider.jsonl"))
            .unwrap()
            .lines()
            .count()
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
fn run(path: &Path, args: &[&str], crash: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_channelkit-hitl"));
    command.arg(args[0]).arg(path).args(&args[1..]);
    command.env_remove("CHANNELKIT_HITL_CRASH_AFTER_SEND");
    if crash {
        command.env("CHANNELKIT_HITL_CRASH_AFTER_SEND", "1");
    }
    command.output().unwrap()
}
fn success(path: &Path, args: &[&str]) {
    let output = run(path, args, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn complete_flow_runs_in_separate_processes_for_both_providers() {
    for provider in ["slack", "whatsapp"] {
        let directory = Directory::new();
        success(&directory.0, &["start", provider]);
        assert_eq!(directory.phase(), Phase::Waiting);
        success(&directory.0, &["resume"]);
        assert_eq!(directory.sends(), 1);
        success(&directory.0, &["decide", "approve", "unapproved-person"]);
        assert_eq!(directory.phase(), Phase::Waiting);
        success(&directory.0, &["decide", "approve"]);
        assert_eq!(directory.phase(), Phase::Approved);
        success(&directory.0, &["resume"]);
        assert_eq!(directory.phase(), Phase::Complete);
        success(&directory.0, &["decide", "deny"]);
        success(&directory.0, &["resume"]);
        assert_eq!(directory.phase(), Phase::Complete);
        assert_eq!(directory.sends(), 2);
    }
}

#[test]
fn process_death_after_provider_acceptance_releases_lock_but_never_repeats_send() {
    for provider in ["slack", "whatsapp"] {
        for stage in ["approval", "reply"] {
            let directory = Directory::new();
            let output = if stage == "approval" {
                run(&directory.0, &["start", provider], true)
            } else {
                success(&directory.0, &["start", provider]);
                success(&directory.0, &["decide", "approve"]);
                run(&directory.0, &["resume"], true)
            };
            assert_eq!(output.status.code(), Some(86));
            assert_eq!(
                directory.phase(),
                if stage == "approval" {
                    Phase::SendingApproval
                } else {
                    Phase::SendingReply
                }
            );
            let sends = directory.sends();
            let output = run(&directory.0, &["resume"], false);
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains("reconcile"));
            assert_eq!(directory.sends(), sends);
            if stage == "approval" {
                let output = run(&directory.0, &["decide", "approve"], false);
                assert!(!output.status.success());
                let error = String::from_utf8_lossy(&output.stderr);
                assert!(error.contains("reconcile"));
                assert!(!error.contains("panicked"));
                assert_eq!(directory.sends(), sends);
            }
        }
    }
}
