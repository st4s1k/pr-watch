---
name: an-update-swaps-the-code-only-between-two-watcher
date: 2026-10-06
section: product
state: in force
---

# An update swaps the code only between two watcher checks.

The swap (the app's two renames, a checkout's
fast-forward) holds the check's lock, `.pr-watchd.lock` (`bin/core/runlocks.py`). It waits for a running check, at
most 5 min, then changes nothing and says so ("a PR check still ran"; the automatic update tries again in 30 min). No
check starts mid-swap. The watcher's update step runs after its check has let go of that lock. A check that still
meets new code under it (an older release's update, a pull by hand) ends at its first failing step. It leaves one
actions.log line and no error record (`bin/codeswap.py`). The next check runs on the new code.
Why: 2026-10-06, the update to v1.91.0 replaced `bin/` while a check ran. That check then imported a module the
release had removed and reported "background failed: No module named 'channeljoin'" for a cycle.
