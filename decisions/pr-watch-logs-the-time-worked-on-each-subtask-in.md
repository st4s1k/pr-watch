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
Why: Jira refuses the move to Pending on a subtask with no time logged (API-8102 to 8216, 2026-11-04). The maintainer,
from the API-8073 session: "in reality it should log the real time from plan start until it is approved, and if there
are changes comments addressed in-between, fix sessions, etc, that time should be added to the ticket time ... to be
automated". Then picked session time without waits, and splitting a fix session's time by the PRs it pushed
(2026-11-04 00:20).

Then (2026-12-18, dev chat pick, a bug with one fix): a session that ends keeps its time as owed, in the same write as its
end, and the next check that reaches Jira logs it, then moves the ticket. So a time Jira did not take at the end, or that
no ticket board could post (a session closed by a review start), is no longer lost. An owed time is tried once per check
for at most 30 days, the days Claude Code keeps a conversation file; then it is dropped and a failed post's error says to log
it by hand. The kept mark and a look in Jira first stay the guards against a double entry.
