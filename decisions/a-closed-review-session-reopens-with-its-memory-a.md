---
name: a-closed-review-session-reopens-with-its-memory-a
date: 2026-10-03
section: product
state: in force
---

# A closed review session reopens with its memory; a new head always gets a new session.

Open terminal on a PR
whose pass's window has closed starts its latest session again (`claude --resume`). It runs in that pass's own
folder, with the same list and hook. Reopen terminal is on the card. Nothing is typed into it. Its top line says how
far the PR moved. The newer session wins. While a newer pass of the PR runs, is queued or ran since, the hook
refuses every change from the reopened one ("close this terminal and reopen it"). Reading stays allowed. Export
saves any session's history as Markdown, in code. One exception: the findings file of the push `threadread.py start`
handed it, while it reads, whatever is queued (the queue waits for that reading). Start hands no push whose file the
hook would refuse (bin/newerreview.py). A fresh window answering your session (its review's own could not come back)
is newer than every pass that started before it opened.
Why: the maintainer: "I want to be able to resume any session (under the hood) that had a terminal just by
clicking open terminal, and if it was closed, resume it", then "the new session is priority, I want the session
to check before making any changes if a newer session is active and inform the user, and suggest to close the
terminal and reopen it", and "if the user needs the history of that old session there should be an export button".
