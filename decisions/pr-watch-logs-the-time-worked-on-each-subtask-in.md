---
name: pr-watch-logs-the-time-worked-on-each-subtask-in
date: 2026-11-04
section: how-we-build
state: in force
---

# PR Watch logs the time worked on each subtask in Jira by itself (2026-11-04).

Every session on a subtask (plan,
build, fix, check, conflict) logs its time on the subtask's key when it ends, never on the story's. The time is the
session's span minus each stretch of over 15 minutes with no turn. So a night waiting for Build it or days waiting for
a reviewer count nothing. A session that pushed to several PRs splits its time evenly across their subtasks. The time
so far is logged before the move to Pending. `prw jira worklog <KEY> <time> [--comment] [--started] [--dry-run]` stays
for corrections, and a move Jira refuses with a 400 prints the fields that move needs.
Why: Jira refuses the move to Pending on a subtask with no time logged (API-4843 to 4847, 2026-11-04). The maintainer,
from the API-4668 session: "in reality it should log the real time from plan start until it is approved, and if there
are changes comments addressed in-between, fix sessions, etc, that time should be added to the ticket time ... to be
automated". Then picked session time without waits, and splitting a fix session's time by the PRs it pushed
(2026-11-04 00:20).
