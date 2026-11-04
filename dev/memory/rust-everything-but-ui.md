---
name: rust-everything-but-ui
description: "PR Watch and its dev tools are Rust for everything but UI; no Python, no TS/JS outside UI, no shell scripts; app first, then dev tools"
metadata:
  node_type: memory
  type: project
  originSessionId: 537d8f00-a76e-40c0-bc9a-86c5ee164bc4
  modified: 2026-10-29T22:31:49.538Z
---

Since 2026-10-30, PR Watch's backend and its dev tools are Rust. JavaScript/TypeScript only for UI (the page; since
2026-11-05 the settle mod of about 20 lines, which runs /clear and "resume" in the dev chat, since Claude Code loads
only JS mods; the /devboard plugin is gone). No Python after the switch. No
shell scripts, since they don't run on Windows: each becomes a `prw` command or a dev tools command. Order: the app's
Rust items first (they take the shipped shell scripts), the dev tools (runner, run-queue.sh, setup, git hooks) right
after the switch; the board's reader goes to Rust now. DECISIONS "Rust for everything but UI".

**Why:** the maintainer: "no JS/typescript except UI, no python, just rust for backend, btw shell scripts are not
cross-platform, gotta use rust there I think as well", then quiz "App first, then dev tools".

**How to apply:** never propose new Python, TypeScript or shell for backend or tools work; a new script is a Rust
command. Plan cheap and fast ([[fast-and-cheap]]). Until each part moves, fix the old code only when needed.
