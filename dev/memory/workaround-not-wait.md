---
name: workaround-not-wait
description: a PR Watch bug that blocks the maintainer's job work gets a temporary workaround at once, with what exists; the queued fix comes later
metadata:
  type: feedback
---

When a PR Watch bug blocks the maintainer's real work (a PR's fix, rebase or push), queue the fix AND give a
temporary way through at once with what already works: another session that can do the step, a manual command, a
PR Watch button. Never leave the job PR waiting for the bug runner.

**Why:** the maintainer, 2026-10-19, after #107 and #109 sat idle behind bugs 22 and 23: "I don't like that my actual
job work is blocked by PR Watch fixes ... it doesn't have to block the work, you should provide temporary fixes with
what we have".

**How to apply:** with the fix queued, name the workaround in the same reply; a push to a job PR is outward-facing:
state it in one line and do it on the maintainer's yes. Related: [[no-app-job-from-dev]], [[github-side-split]].
