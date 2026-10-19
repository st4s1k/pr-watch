---
name: dev-no-orders-on-session-work
description: "pr-watch-dev never tells a PR Watch session how to do its job; it points at the rule (a PR's rebase/test/push is its fix session's, via change)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: f6df319f-35e6-479b-92a9-c3ed4bd27426
  modified: 2026-10-19T12:20:21.460Z
---

pr-watch-dev does not decide how a PR Watch session does its work. When a step is stuck, I check who owns it by the
rule and point there: a PR's rebase, test run and push go to that PR's fix session through `pr-watch-ctl.sh change`;
the story's implementing session only builds and collects statuses. If the owner can't do the step (a missing
command), I give the workaround for that owner (e.g. move its clean worktree) and queue the app fix.

**Why:** 2026-10-19, #108/#109: I ordered API-4664 · Implementing to rebase and push both PRs itself. It cost it
hours while the fix sessions sat idle. The maintainer: "you should've delegated, it's not pr-watch-dev domain of
responsibility to decide how you do your work here ... this is a problem that needs to be addressed".

Same day, second correction: I also messaged the fix sessions myself. The chain is dev > impl > fix/review sessions,
both ways ([[sessions-report-to-dev]]).

**How to apply:** write only to the story's implementing session, never to its fix or review sessions; before any message that tells a session to do a git/test/push step, check DECISIONS "each PR gets a
fix session of its own" and send it to the fix session's side instead. Related: [[sessions-decide-simple-choices]],
[[github-side-split]], [[no-app-job-from-dev]], [[workaround-not-wait]].
