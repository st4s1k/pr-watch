---
name: rust-everything
description: "PR Watch + dev tools all Rust, UI too since egui; no Python, no new TS/JS, no shell scripts; a new script = a Rust command; build briefs say no Python"
metadata:
  node_type: memory
  type: project
  originSessionId: 880ff1e0-6cfc-43bb-942f-35d0287632ab
  modified: 2026-11-22T00:51:22.496Z
---

Backend + dev tools Rust since 2026-10-30 (DECISIONS "Rust for everything but UI"); UI Rust too since 2026-11-20 (window + devboard → egui, item egui-window; web page + Swift shell go in its part 15). JS only where a host demands: settle mod (Claude Code loads only JS mods), old web page until egui replaces it (no new work there). No Python. No shell scripts (no Windows). New script = a `prw`/`prw-dev` command. `python_gone` block in crates/prw/tests/testsuite/code.rs guards .py; nothing guards .sh.
Why: 2026-10-30 "no JS/typescript except UI, no python, shell scripts are not cross-platform", quiz "App first, then dev tools"; 2026-11-22 "now UI is rust as well".
- Every build agent brief: "no Python, not even a throwaway script" (2026-11-14 a build agent wrote apply.py for a text edit).
- Say "Rust for everything", not "everything but UI".
