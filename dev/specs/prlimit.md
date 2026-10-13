# PR lists read every open PR, not the first 30

From the error-handling audit of 2026-10-01 (the maintainer: "is everything monitored, observable and error handled in code?"), each path read end to end.
- bin/watch-prs.py ~293, dashboard/server.py ~778, bin/prwatch.py ~2103: `gh pr list` without `--limit`
  (gh's default: 30). In a repo with 35 open PRs the 5 oldest are never checked, shown or reviewed, their marks are
  dropped as if closed (watch-prs.py ~297), and when one comes back into the 30 it is a "new PR": a second
  notification and a second pass.

Build: every `gh pr list` passes `--limit 500` (one constant in prwatch); a list that comes back full reports a
warning in Errors ("<repo>: 500 open PRs or more: the oldest are not watched"). Marks are dropped only for PRs gh
says are closed or merged, never for ones missing from a full list. Tests (fake gh): 35 open PRs all show and are
checked; a full list warns; no second "new PR" when one reappears.
