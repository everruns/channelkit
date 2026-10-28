use std::process::Command;
#[test]
fn live_smokes_fail_closed_without_opt_in_and_credentials() {
    for provider in ["discord", "teams", "github", "linear", "x"] {
        let output = Command::new(env!("CARGO_BIN_EXE_channelkit-providers"))
            .args(["--live", provider])
            .env_clear()
            .env(
                "LLVM_PROFILE_FILE",
                std::env::var("LLVM_PROFILE_FILE")
                    .unwrap_or_else(|_| "/tmp/channelkit-child-%p.profraw".into()),
            )
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("CHANNELKIT_LIVE_PROVIDER"));
        let output = Command::new(env!("CARGO_BIN_EXE_channelkit-providers"))
            .args(["--live", provider])
            .env_clear()
            .env(
                "LLVM_PROFILE_FILE",
                std::env::var("LLVM_PROFILE_FILE")
                    .unwrap_or_else(|_| "/tmp/channelkit-child-%p.profraw".into()),
            )
            .env("CHANNELKIT_LIVE_PROVIDER", provider)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            !output
                .stdout
                .windows(b"API acceptance confirmed".len())
                .any(|v| v == b"API acceptance confirmed")
        );
    }
}
#[test]
fn offline_tour_exercises_all_six_and_invalid_modes_fail() {
    let output = Command::new(env!("CARGO_BIN_EXE_channelkit-providers"))
        .arg("--offline")
        .env_clear()
        .env(
            "LLVM_PROFILE_FILE",
            std::env::var("LLVM_PROFILE_FILE")
                .unwrap_or_else(|_| "/tmp/channelkit-child-%p.profraw".into()),
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    for provider in ["discord", "teams", "github", "linear", "x", "web"] {
        assert!(stdout.contains(&format!("{provider}:")));
    }
    assert!(stdout.contains("text-delta"));
    for args in [vec![], vec!["--invalid"], vec!["--live", "unsupported"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_channelkit-providers"))
            .args(args)
            .env_clear()
            .env(
                "LLVM_PROFILE_FILE",
                std::env::var("LLVM_PROFILE_FILE")
                    .unwrap_or_else(|_| "/tmp/channelkit-child-%p.profraw".into()),
            )
            .env("CHANNELKIT_LIVE_PROVIDER", "unsupported")
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
}
