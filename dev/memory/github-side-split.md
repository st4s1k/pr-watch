---
name: github-side-split
description: "Agreed 2026-10-13 with the api ticket-workflow session: PR Watch owns a covered PR's GitHub side, the session the code and Jira"
metadata:
  type: project
---

Agreed 2026-10-13 with API-023-api (the maintainer: "you have the authority over ticket-workflow, pr-watch-dev
has the authority over the app, find a way to play along nicely"). On a PR PR Watch covers:
- PR Watch: Auto-rebase (one switch for all repos, 08:00–20:00) rebases and retargets; Auto-merge merges.
- The session: fixes, pushes only after PR Watch's "push the fixes" message (no asking the maintainer), runs
  post-replies right after, resolves threads by its own rules; all of Jira.
- The session rebases only when Auto-rebase is off or PR Watch skipped the PR.
ticket-workflow §7 and §11 were changed to match; it reads auto_rebase/auto_merge from config.json until a
`switches` command exists.

**Why:** two rebase races on api #197 (2026-10-12, 2026-10-13) and replies stranded when the session pushed
without PR Watch's word (an open "your call" holds that word for the whole PR).

**How to apply:** app changes on rebase, push or replies must keep this split; tell the api session when
(a) the rebase message or (b) `switches` ships. Related: [[open-questions]], [[autorebase-tell-on-ship]].
