---
name: rust-everything
description: "PR Watch and its dev tools are all Rust, UI too since the egui move; no Python, no new TS/JS, no shell scripts; a new script is a Rust command"
metadata:
  node_type: memory
  type: project
  originSessionId: 880ff1e0-6cfc-43bb-942f-35d0287632ab
  modified: 2026-11-22T00:51:22.496Z
---

Since 2026-10-30 the backend and dev tools are Rust (DECISIONS "Rust for everything but UI"). Since 2026-11-20 the UI is Rust too: the window and the devboard move to egui (item egui-window), and the web page and Swift shell go in its part 15. JS stays only where a host demands it: the settle mod, since Claude Code loads only JS mods, and the old web page until egui replaces it (no new work there). No Python. No shell scripts, they do not run on Windows. A new script is a `prw` or `prw-dev` command. The `python_gone` block in crates/prw/tests/testsuite/code.rs guards .py, nothing guards .sh.

**Why:** 2026-10-30 "no JS/typescript except UI, no python, shell scripts are not cross-platform", quiz "App first, then dev tools". The maintainer, 2026-11-22: "now UI is rust as well".

- Every build agent brief says "no Python, not even a throwaway script". On 2026-11-14 a build agent wrote apply.py for a text edit.
- Say "Rust for everything", not "everything but UI".
