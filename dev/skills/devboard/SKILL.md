---
name: devboard
description: Open PR Watch (Dev), building or updating /Applications/PR Watch (Dev).app from the latest shipped release tag first. Use when asked to open the devboard or /devboard.
disable-model-invocation: true
allowed-tools: Bash(~/.cargo/bin/cargo build --release --quiet --manifest-path dev/board-window/Cargo.toml) Bash(dev/board-window/target/release/prw-dev *)
metadata:
  skill-docs-version: "6"
---

Run only when asked.

1. Run `~/.cargo/bin/cargo build --release --quiet --manifest-path dev/board-window/Cargo.toml`. cargo is not on this shell's PATH.
2. Run `dev/board-window/target/release/prw-dev run dev-edition --open` and say its line.
