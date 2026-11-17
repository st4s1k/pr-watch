---
name: the-prs-tickets-session-hears-each-rebase-move-and
date: 2026-10-13
section: product
state: in force
---

# The PR's ticket's session hears each rebase, move and skip by pr-watch in one line, and answers nothing.

After
Auto-rebase, Rebase now, a stacked move or a new base after the PR below merged, pr-watch puts a line in the PR's
thread. The line says what it moved onto, the new head and the patches word ("rebased onto main a718468, new head
9f8e7d6, patches unchanged"). Or it says a skip's why and whose ("…, yours to do"; a push made meanwhile, "pr-watch
tries again at its next check", only with Auto-rebase on). Auto-fix's rule holds: only with the PR's Auto-fix on,
never to a session stopped or that said not mine. Once per (main head, PR head) and outcome; no ack, no clock. PR
Watch's own fixer hears no skip (pr-fix never rebases on main). The words are the rebase plugin's (`session_line()`);
the host's `rebase.done` point brings each result to `bin/rebasetell.py`.
Why: on 2026-10-13 a ticket's session had Auto-rebase and its own rebase race twice for one branch. Its push lost the
lease, because nothing told it pr-watch had rebased. Now ticket-workflow rebases only when Auto-rebase is off or
pr-watch skipped the PR, so it must hear both.
