---
name: what-people-see-is-named-pr-watch-and-pr-watch
date: 2026-10-29
section: how-we-build
state: in force
---

# What people see is named PR Watch and PR Watch Session; `prw` stays the command you type (2026-10-29).

The app's
process is "PR Watch" (Tauri names it after the product). Each session host runs as "PR Watch Session" (on Linux
`pr-watch-session`, by its naming rules). So Task Manager and Activity Monitor show one entry per working session.
Each entry reads as part of PR Watch, the way browsers show "<name> Helper". On Windows every binary carries the
description "PR Watch" or "PR Watch Session", which Task Manager's main list shows instead of the file name. `prw` is
the short command (`prw attach`, `prw sessions`), like `gh` for GitHub. The host is the same code under its second
name (a copy or a small binary of its own; the Rust spec says which). The phrase "one binary `prw`" holds for the
commands.

Why: the maintainer, 2026-10-29: "prw - is that a good name for a polished product, I imagine it would be a process
name somewhere in task manager or activity, what would it communicate?", then "go, name them PR Watch and PR Watch
Session". Several unexplained `prw` entries, each with Claude under it, would look suspicious rather than polished.
