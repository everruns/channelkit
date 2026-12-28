set shell := ["bash", "-euo", "pipefail", "-c"]

check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    cargo test --locked -p channelkit-echo --example ui
    python3 scripts/check.py
    python3 -m unittest discover -s scripts -p '*_test.py'
    python3 scripts/probe.py

pre-push: check

test:
    cargo test --workspace

example:
    cargo run --locked -p channelkit-echo --example ui
    cargo run --locked -p channelkit-echo -- --offline
    cargo run --locked -p channelkit-hitl -- demo
    cargo run --locked -p channelkit-providers -- --offline
    cargo run --locked -p channelkit-webhook-service -- demo

ui:
    mkdir -p target
    cargo run --locked -p channelkit-echo --example ui -- --html > target/channelkit-ui.html
    @echo "Open target/channelkit-ui.html in your browser."

coverage:
    cargo llvm-cov --workspace --ignore-filename-regex '(channelkit-test-support|examples)/' --fail-under-lines 95 --summary-only

coverage-host:
    CARGO_TARGET_DIR=target/host-coverage cargo llvm-cov -p channelkit-webhook-service --no-default-ignore-filename-regex --ignore-filename-regex '(tests/|examples/hitl/|crates/|/\.cargo/|/rustc/|/\.rustup/)' --fail-under-lines 95 --summary-only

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

release-check: check coverage coverage-host example probe package site
    python3 scripts/release_check.py

# Initial alpha only; the default full v0.1 gate remains separate and unchanged.
release-check-alpha: check coverage coverage-host example probe package site
    python3 scripts/release_check.py --alpha

# Explicitly opted-in designated provider; this smoke is API acceptance, not full E2E.
live-provider provider:
    doppler run -- cargo run -p channelkit-providers -- --live {{provider}}

ui-playground:
    mkdir -p target
    cargo run --locked -p channelkit-web --example playground > target/channelkit-playground.html

charts:
    mkdir -p target/charts
    cargo run --locked -p channelkit-web --example charts > target/charts/index.html
    cargo run --locked -p channelkit-charts --example gallery -- target/charts

# Compare local checkouts without fetching a branch or adding a Cargo dependency.
chart-parity tuika="../tuika":
    python3 scripts/check_tuika_charts.py "{{tuika}}"
