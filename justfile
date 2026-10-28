set shell := ["bash", "-euo", "pipefail", "-c"]

check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    python3 scripts/check.py
    python3 scripts/probe.py

pre-push: check

test:
    cargo test --workspace

example:
    cargo run -p channelkit-echo -- --offline
    cargo run -p channelkit-hitl -- demo
    cargo run -p channelkit-providers -- --offline

coverage:
    cargo llvm-cov --workspace --ignore-filename-regex '(channelkit-test-support|examples)/' --fail-under-lines 95 --summary-only

live-slack:
    doppler run -- cargo run -p channelkit-echo -- --live-slack

live-whatsapp:
    doppler run -- cargo run -p channelkit-echo -- --live-whatsapp

package:
    python3 scripts/package.py

site:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    python3 scripts/build_site.py

adopter:
    python3 scripts/everruns_consumer.py

live-slack-messaging:
    doppler run -- cargo run -p channelkit-echo -- --live-slack-messaging

probe:
    python3 scripts/probe.py

test-integration:
    cargo test --workspace --tests

test-adopter: adopter

check-knowledge:
    python3 scripts/check.py

check-docs: site

check-channel-policy:
    python3 scripts/check.py

check-library-boundary:
    python3 scripts/check.py

release-check: check coverage example probe package site
    python3 scripts/release_check.py

# Explicitly opted-in designated provider; this smoke is API acceptance, not full E2E.
live-provider provider:
    doppler run -- cargo run -p channelkit-providers -- --live {{provider}}
