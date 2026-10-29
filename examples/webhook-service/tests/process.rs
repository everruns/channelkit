use channelkit::Provider;
use channelkit_webhook_service::{demo, store::Database};
use std::{path::Path, time::Duration};
fn binary() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_channelkit-webhook-service"))
}
#[tokio::test]
async fn complete_demo_runs_real_http_sqlite_and_restart_for_both_providers() {
    let output = tokio::process::Command::new(binary())
        .arg("demo")
        .kill_on_drop(true)
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("slack: signed HTTP -> SQLite commit -> process restart"));
    assert!(text.contains("whatsapp: signed HTTP -> SQLite commit -> process restart"));
    assert!(text.contains("no live-provider proof"));
}
#[tokio::test]
async fn process_death_after_native_http_acceptance_never_repeats_approval_or_final_reply() {
    let mock = demo::MockProvider::start().await.unwrap();
    let client = demo::client().unwrap();
    for provider in [Provider::Slack, Provider::Whatsapp] {
        for during_reply in [false, true] {
            let directory = demo::directory("crash");
            let before = mock.sends.lock().unwrap().len();
            let service = demo::ServiceProcess::start(
                binary(),
                &directory,
                &mock.origin,
                !during_reply,
                false,
            )
            .await
            .unwrap();
            let input = demo::message(provider, 1).unwrap();
            assert_eq!(
                demo::deliver(&client, &service.origin, provider, input.clone())
                    .await
                    .unwrap()
                    .status(),
                200
            );
            let decision = if during_reply {
                let waiting = demo::wait_phase(&client, &service.origin, "Waiting")
                    .await
                    .unwrap();
                Some(
                    demo::decision(&waiting.snapshot, true, &waiting.snapshot.allowed_actor, 2)
                        .unwrap(),
                )
            } else {
                None
            };
            service.stop().await.unwrap();
            if let Some(decision) = &decision {
                let service =
                    demo::ServiceProcess::start(binary(), &directory, &mock.origin, true, false)
                        .await
                        .unwrap();
                assert_eq!(
                    demo::deliver(&client, &service.origin, provider, decision.clone())
                        .await
                        .unwrap()
                        .status(),
                    200
                );
                service.stop().await.unwrap();
            }
            let mut crash =
                demo::ServiceProcess::start(binary(), &directory, &mock.origin, false, true)
                    .await
                    .unwrap();
            let exit = tokio::time::timeout(Duration::from_secs(10), crash.child.wait())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(exit.code(), Some(86));
            let service =
                demo::ServiceProcess::start(binary(), &directory, &mock.origin, false, false)
                    .await
                    .unwrap();
            let run = demo::runs(&client, &service.origin)
                .await
                .unwrap()
                .remove(0);
            assert_eq!(
                run.phase,
                if during_reply {
                    "SendingReply"
                } else {
                    "SendingApproval"
                }
            );
            assert!(run.blocked);
            assert!(run.error.is_some());
            let receipt_count = if during_reply { 2 } else { 1 };
            assert_eq!(mock.sends.lock().unwrap().len(), before + receipt_count);
            let retry = decision.unwrap_or(input);
            assert_eq!(
                demo::deliver(&client, &service.origin, provider, retry)
                    .await
                    .unwrap()
                    .status(),
                200
            );
            tokio::time::sleep(Duration::from_millis(250)).await;
            assert_eq!(mock.sends.lock().unwrap().len(), before + receipt_count);
            service.stop().await.unwrap();
            let db = Database::open(&directory, Default::default()).unwrap();
            assert!(db.runs().unwrap()[0].blocked);
        }
    }
}
#[tokio::test]
async fn cli_is_loopback_only_and_live_credentials_never_silently_skip() {
    for args in [
        vec![],
        vec!["unknown"],
        vec![
            "serve",
            "/tmp/unused-channelkit-service",
            "--live",
            "--crash-after-send",
        ],
    ] {
        let output = tokio::process::Command::new(binary())
            .args(args)
            .kill_on_drop(true)
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
    }
    for (address, expected) in [
        ("not-a-socket", "invalid"),
        ("0.0.0.0:3000", "invalid"),
        ("127.0.0.1:0", "CHANNELKIT_SERVICE_PROVIDERS"),
    ] {
        let output = tokio::process::Command::new(binary())
            .args(["serve"])
            .arg(demo::directory("missing"))
            .arg("--live")
            .env_remove("CHANNELKIT_SERVICE_PROVIDERS")
            .env("SERVICE_LISTEN", address)
            .kill_on_drop(true)
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
}

#[cfg(unix)]
#[tokio::test]
async fn interactive_controls_and_graceful_shutdown_work_with_the_standalone_mock() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let directory = demo::directory("interactive");
    let mut child = tokio::process::Command::new(binary())
        .arg("serve")
        .arg(&directory)
        .arg("--offline")
        .env_remove("SERVICE_TEST_API_ORIGIN")
        .env("SERVICE_LISTEN", "127.0.0.1:0")
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    let origin = line.trim().strip_prefix("Listening ").unwrap();
    let client = demo::client().unwrap();
    let output = tokio::process::Command::new(binary())
        .args(["send-demo", origin, "slack"])
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let waiting = demo::wait_phase(&client, origin, "Waiting").await.unwrap();
    let output = tokio::process::Command::new(binary())
        .args(["decide-demo", origin, &waiting.id, "approve"])
        .output()
        .await
        .unwrap();
    assert!(output.status.success());
    demo::wait_phase(&client, origin, "Complete").await.unwrap();
    assert!(
        std::process::Command::new("kill")
            .args(["-INT", &child.id().unwrap().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let exit = tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(exit.success());
    for args in [
        vec!["send-demo"],
        vec!["send-demo", "https://example.com", "slack"],
        vec!["send-demo", "http://127.0.0.1:1", "discord"],
        vec!["decide-demo", "http://127.0.0.1:1", "missing", "invalid"],
    ] {
        let output = tokio::process::Command::new(binary())
            .args(args)
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
    }
}
#[cfg(unix)]
#[tokio::test]
async fn live_configuration_can_accept_to_sqlite_while_execution_is_explicitly_paused() {
    use tokio::io::{AsyncBufReadExt, BufReader};
    let directory = demo::directory("configured");
    let mut child = tokio::process::Command::new(binary())
        .arg("serve")
        .arg(&directory)
        .args(["--live", "--paused"])
        .env("SERVICE_LISTEN", "127.0.0.1:0")
        .env("CHANNELKIT_SERVICE_PROVIDERS", "slack,whatsapp")
        .env("SERVICE_ADMIN_TOKEN", demo::ADMIN_TOKEN)
        .env("SLACK_TEAM_ID", "T-demo")
        .env("SLACK_BOT_TOKEN", "synthetic-not-live")
        .env(
            "SLACK_SIGNING_SECRET",
            channelkit_hitl::fixtures::SIGNING_SECRET,
        )
        .env("SLACK_APPROVER_ID", "U-approver")
        .env("WHATSAPP_PHONE_NUMBER_ID", "P-demo")
        .env("WHATSAPP_ACCESS_TOKEN", "synthetic-not-live")
        .env(
            "WHATSAPP_APP_SECRET",
            channelkit_hitl::fixtures::SIGNING_SECRET,
        )
        .env("WHATSAPP_VERIFY_TOKEN", "synthetic-get-token")
        .env("WHATSAPP_APPROVER_ID", "15550000001")
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    let origin = line.trim().strip_prefix("Listening ").unwrap();
    let client = demo::client().unwrap();
    // No worker is started, so synthetic credentials can never reach external APIs.
    let response=client.get(format!("{origin}/webhooks/whatsapp/whatsapp?hub.mode=subscribe&hub.verify_token=synthetic-get-token&hub.challenge=123")).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "123");
    let status: serde_json::Value = client
        .get(format!("{origin}/status"))
        .bearer_auth(demo::ADMIN_TOKEN)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status, serde_json::json!({}));
    assert!(
        std::process::Command::new("kill")
            .args(["-INT", &child.id().unwrap().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
    for providers in ["unsupported", "discord", "slack,slack"] {
        let output = tokio::process::Command::new(binary())
            .arg("serve")
            .arg(demo::directory("bad-config"))
            .args(["--live", "--paused"])
            .env("SERVICE_LISTEN", "127.0.0.1:0")
            .env("CHANNELKIT_SERVICE_PROVIDERS", providers)
            .env_remove("SLACK_BOT_TOKEN")
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
    }
}
