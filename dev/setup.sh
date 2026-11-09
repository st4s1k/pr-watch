#!/bin/bash
# setup.sh: this Mac ready to develop pr-watch from this clone (README.md). It builds prw-dev, rustup first on a Mac with no
# Rust, and hands its parts to `prw-dev run setup` (board-window/src/cmds/devsetup/). A forwarder until the Rust move's part 8.
set -u
T=$(cd "$(dirname "$0")" && pwd -P)      # the tools root: the clone's dev/
CARGO=$HOME/.cargo/bin/cargo P=$T/board-window/target/release/prw-dev
RUSTUP="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path"
[ -x "$CARGO" ] || bash -c "$RUSTUP" >/dev/null 2>&1 || { echo "Rust: rustup failed (offline?): $RUSTUP"; exit 1; }
[ -x "$P" ] || echo "Building prw-dev: the first build takes a few minutes"
"$CARGO" build -q --release --manifest-path "$T/board-window/Cargo.toml" || { echo "prw-dev did not build"; [ -x "$P" ] || exit 1; }
PR_WATCH_TOOLS="$T" exec "$P" run setup "$@"
