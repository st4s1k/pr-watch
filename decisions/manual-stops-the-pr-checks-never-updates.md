---
name: manual-stops-the-pr-checks-never-updates
date: 2026-10-03
section: product
state: in force
---

# Manual stops the PR checks, never updates.

In Manual the watcher still looks for a new release every
`update_check_interval` (a failed look again after 30 min) and, with auto-update on, installs it. Manual stays
through the update.
Why: an update posts nothing on GitHub; an install paused with auto-update on stayed 17 commits behind.
