---
name: a-queued-review-starts-at-once-while-its-queue-has
date: 2026-10-06
section: product
state: in force
---

# A queued review starts at once while its queue has a free worker.

The check queues each repo's events right after
it read that repo. It runs the start step there (`bin/startsoon.py`), not at the end of the whole check. It is the
same start step, start.lock and checks as Review now. The checks are the switches, the working hours, the limits, the
wait for an author and a head already reviewed. One that must wait stays queued. Your own PRs are queued as before,
right after the cards are written, and start there. So within a queue the order holds among what is queued at that
moment. A PR of a repo read later in the check comes after one that started already. Between two checks the tick
(every 10 s) starts the next, not at the next check. It does so when a worker comes free (a pass ends, its time limit,
your Stop). After the end of a pass on someone else's PR (`watch-prs.py release`, end-pass) that tick is a check, the
one its end asks for. Its card leaves Reviewing now ("A pass of this Mac that ended after its card's GitHub data was
read wins over that data"), and the check starts it. A private review's or a conflict pass's end asks for none, so the
tick starts it alone. A session that died does not count (a Claude Code that fails at its start would take the queue
one PR a tick). Nor does an Update's or Shut down's Stop. While a start fails (failing.json) only the end of the check
tries it again. The hold is on that repo's PRs (a folder, clone or fetch), that PR (its own start), or every PR (not
logged in, tmux).
Why: the maintainer: "my prs new review shows Go first, while a new worker hasn't picked up the job yet, even though
there were free workers", then "what's the point of go first if it automatically picked up and there's little time it
is visible".
