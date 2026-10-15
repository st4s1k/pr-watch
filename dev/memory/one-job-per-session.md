---
name: one-job-per-session
description: delegate side work to a background agent or another session; a session keeps one responsibility
metadata:
  node_type: memory
  type: feedback
  originSessionId: c946741b-7ccd-403c-af5e-6955e3b84a5c
  modified: 2026-10-15T09:07:03.042Z
---

Delegate: a session keeps one responsibility. A side job (a merge that waits, a ticket session's PR Watch problem, a
one-off) goes to a background agent or another session with a self-contained prompt; this session relays the outcome.

**Why:** the maintainer, 2026-10-15, after one pr-watch-dev session ran the overnight watch, a hand-branch merge, a
release copy, Amphetamine help and API-4664's guard problem: "delegate, try not to have multiple responsibilities in
one session".

**How to apply:** before taking on a second kind of work, hand it off (Agent in the background, or SendMessage to the
session that owns it); keep a watch cron to one check. See [[sessions-report-to-dev]], [[one-offs-cleaned-up]].
