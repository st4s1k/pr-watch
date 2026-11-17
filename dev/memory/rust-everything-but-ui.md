---
name: rust-everything-but-ui
description: "PR Watch and its dev tools are Rust except UI: no Python, no TS/JS outside UI, no shell scripts; a new script is a Rust command"
metadata:
  type: project
---

Since 2026-10-30 the backend and dev tools are Rust (DECISIONS "Rust for everything but UI"). JS/TS only for UI (the page, the ~20-line settle mod, since Claude Code loads only JS mods). No Python. No shell scripts, they do not run on Windows. A new script is a `prw` or `prw-dev` command. Fix old code only when needed until each part moves. The `python_gone` block in crates/prw/tests/testsuite/code.rs guards .py, nothing guards .sh.

**Why:** 2026-10-30 "no JS/typescript except UI, no python, shell scripts are not cross-platform", quiz "App first, then dev tools".

- Every build agent brief says "no Python, not even a throwaway script". On 2026-11-14 a build agent wrote apply.py for a text edit.
