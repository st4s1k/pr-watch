---
name: the-dev-side-is-typescript-except-the-dev-boards
date: 2026-10-06
section: how-we-build
state: retired
---

# (Retired 2026-12-21) the dev side is TypeScript, except the dev board's window (Rust, egui); PR Watch moves to Rust. New dev work is TypeScript from the start.

Everything under `dev/` (the runner, the dev board, its readers and tools) is TypeScript.
PR Watch itself (`bin/`, `dashboard/`, `skills/`) stays Python and plain JS (ships with nothing to install). A queued
tools item names TypeScript modules, never a Python file to extend. A build that changes a Python file under `dev/`
ports it in the same build when it is small, else queues its port next. The Python copies of a job that has a
TypeScript twin go. Why: the long-run plan ("yes to all", 2026-10-06; the runner's port began 2026-10-07, b1b723723)
lived only in a memory note. So no groom checked items against it. New Python kept landing beside its TypeScript
twins (groom, queuedir). The queue as a folder, part 2, took 138 min and 35 files for one lane. On 2026-10-22, the maintainer asked to finish the migrations cleanly. New queue items should follow the latest decision right away.
Was: The dev side is TypeScript; PR Watch stays Python. New dev work is TypeScript from the start.
Then (2026-10-23): ported in one go, not file by file (overrides rule 3 of "PR Watch is a pet project"). Every .py
under `dev/` is TypeScript but the 9 of `dev/specs/ts-kept.txt` (the pictures that drive PR Watch's own Python, and
their tests). `devboard/check.sh readers` fails on any other. A tool is `runner/ts/tools/<name>.mjs`, run as
`run-queue.sh <name>`. On 2026-10-23, the maintainer asked for fast focused edits, checking what breaks, fixing it, and moving on.
Dev board rules come from 2026-10-06, when the maintainer asked for clean modular TSX code that is easy to read and improve. They are TSX
components
on the engine's own elements, one file per part of the board, and shared pieces written once (`hooks/`, `ui/`). The
data
is typed once (`hooks/model.ts`). No file is over 300 lines (ended 2026-11-13 for Rust: "The code is types with
methods").
Then (2026-10-29): PR Watch moves to Rust ("PR Watch moves to Rust one piece at a time"), and the dev board's
window is Rust (egui); the board's read and the runners stay TypeScript ("The dev board is a window of its own").
Then (2026-11-12): the dev side is Rust. Every command is `prw-dev run <name>`. Only the settle mod and the plugin
folder keep TypeScript.
Retired 2026-12-21: replaced by "Rust for everything but UI (2026-10-30)"; the dev side is Rust (its own Then, 2026-11-12).
