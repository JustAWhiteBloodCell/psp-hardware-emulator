#!/bin/sh
# Everything a change of the desktop app must pass. See docs/launcher.md#tests
set -eu
cd "$(dirname "$0")"
PATH=$PATH:$HOME/.cargo/bin
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --quiet
cargo test --locked --workspace
