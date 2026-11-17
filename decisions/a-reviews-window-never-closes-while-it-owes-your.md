---
name: a-reviews-window-never-closes-while-it-owes-your
date: 2026-10-08
section: product
state: in force
---

# A review's window never closes while it owes your session an answer; one that closed anyway is reopened.

Owed:
your session's question on a finding open now that the review has not answered (talk.json; the answer clock's
own). Its window, its pass's or a reopened one, stays past `stay_open_minutes` until it answers or the finding is
marked. A new pass of the PR gets the question in its start lines and answers it first. A window that ended
owing one (Claude Code quit, the Mac slept) is reopened at the next check with that question. This happens at most
once per 10 min (bin/reviewowes.py). A window you end (End session, Stop, End it) owes nothing it was asked before.
An update, a shut down or the app's Quit is not your choice. The Sessions sheet never calls a waiting window rogue.
While it waits, its card and its Sessions row say "open until it answers your session", never a time
(sessionend.closing()); a time they say counts as its close does. The page grows 81 bytes: `dashboard_bytes` raised.
Why: the maintainer (2026-10-08), on a PR where your session's answer was typed into the review's window. A
description pass then started there and never saw it. The window closed after its 30 min. His words: "I see yellow
and red, and I don't see anybody fixing it", then "yes".
