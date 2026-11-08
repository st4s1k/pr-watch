---
name: devboard
description: Open the PR Watch devboard app, installing it in /Applications first when it is missing.
when_to_use: 'open the devboard, /devboard'
disable-model-invocation: true
allowed-tools: Bash(~/.cargo/bin/cargo build --release --quiet --manifest-path dev/board-window/Cargo.toml) Bash(dev/board-window/target/release/prw-dev *)
metadata:
  skill-docs-version: "6"
---

1. Run `~/.cargo/bin/cargo build --release --quiet --manifest-path dev/board-window/Cargo.toml`. cargo is not on this shell's PATH.
2. Run `dev/board-window/target/release/prw-dev open` and say its line.
