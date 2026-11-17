---
name: reuse-what-time-has-tested-state-in-sqlite-each
date: 2026-10-29
section: how-we-build
state: in force
---

# Reuse what time has tested: state in SQLite, each check sends the whole picture, logs rotated the logrotate way (2026-10-29).

State: PR Watch's state moves from JSON files with lock files into one SQLite database (`pr-watch.db`
in the state folder, WAL). Since 2026-10-29 only prw opens it ("The Rust plan's choices"). Every move is one
transaction, an update names the fields it changes and leaves the rest. Cleanup is a delete, the health check a query.
New state goes there from now on, first the state machine's tables (step 4's part 0). The other JSON state files move
after step 6, planned whole like the move-outs. Logs stay text files for people. State machine: each check sends the
whole current picture of a PR or ticket (every fact, not only what changed). The state acts now on what its row lets
it. When its owner's job ends, the owner reads the picture as it is then. No list of past facts is kept, so one lost
message cannot strand a key (statecharts and Kubernetes controllers work this way). This replaces "kept events wait in
order". Logs: every writer writes through Python's logging (WatchedFileHandler, which follows a moved file; the dev
side the same in its own code). Once a day one step renames each log to `archive/<name>-YYYY-MM-DD.log.gz` and deletes
the days past "Keep logs for N days". This is the logrotate way, because many processes write the same log, and
Python's own midnight rotation is for one process only. A session's own logs are not rotated. They go with the
session's folder N days after it ended. This replaces the daily tar.gz. Not an option: GitHub's auto-merge, update
branch, merge queue or any repo setting; PR Watch keeps its own rebase and merge.

Why: the maintainer, 2026-10-29: "seems like I'm reinventing the bicycle architecture/design-wise ... is there
something we can reuse, that is tested with time, that we can apply, this is not something extremely unusual we are
developing after all", then "yes to 1, 2 and 3" (SQLite for state, the whole picture each check, Python's logging); on
GitHub: "we can't change github settings, repo admins are non existent for all intents and purposes, we can't even
enable the delete merged branch option, we hand to make an workaround with a github action". Found: 37 JSON state
files and 29 lock files in ~/.pr-watch, 170 code files that read log text, and no use of Python's logging. 69 code
files write actions.log from many processes. API-4664 stayed a week in PR open over one lost "done".
Then (2026-11-09 16:35) the maintainer picked "Yes, no outbox (Recommended)". The door is the outbox. A write that
waits is a state of its owner's machine. There is no second table of writes and no relay beside the check's act step.
See "No outbox: the door is the outbox, and a write that waits is a state of its owner's machine".
