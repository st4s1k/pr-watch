---
name: a-session-reports-a-pr-watch-problem-with-one
date: 2026-10-07
section: how-we-build
state: in force
---

# A session reports a PR Watch problem with one command, and asks nobody.

`pr-watch-ctl.sh report "<what went
wrong>" [--pr <repo> <number>] [--detail <text>]` (`bin/errors/ctl.py`) writes one warning record through
the host's report(), source "reported by <caller>". The caller is a session pr-watch started (its tmux session), a
Claude Code session (its name in Claude Code's list), else "a terminal". The record is never a notification by itself.
The same text again counts up. --pr names and links the PR. It prints the record's id. A general command: nothing in
PR Watch names who calls it. The review sessions may run only that one of pr-watch-ctl.sh's commands
(their allowed lists, `jobfiles.report_tools`), as both review prompts spell its path. The private review's
prompt and the pr-review and jira-ticket skills say to report this way, with no question to anyone.
Why: the maintainer (2026-10-07), after a dev session asked "should I tell the pr-watch session…?" and a review
asked "Send it to <the session> and mark f1?" in windows nobody reads: "how do I avoid session insecurity?", then "ok"
to: sessions bring the content, PR Watch owns how it travels.
