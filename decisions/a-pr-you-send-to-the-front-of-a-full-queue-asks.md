---
name: a-pr-you-send-to-the-front-of-a-full-queue-asks
date: 2026-10-07
section: product
state: in force
---

# A PR you send to the front of a full queue asks how; Pause frees a worker and the paused review goes on next.

Go first, Review now, a drag (or Move up) to the top, the panel's row and Resume, while that queue's workers are all
busy: "All 2 PR-review workers are busy. Start web #78 now?" The first choice is "Pause <the review that started by
itself last> and start it" (focused; when you asked for every one that runs, the one you asked for first). The second
is "Add another worker and start it" (the raise ▲ asks for, with its quiet time; past 4 the workers' question still
comes, with its cost). The third is "Wait at the front" (as before; Cancel too). "Do this every time" keeps the answer
(`auto_review.when_busy`: ask, pause, add, wait); Settings › Reviews changes it back. Each running row of the Review
queue (and the panel's row) has Pause (Esc in its session). It is never used during its own start or end step (it
lands right after). The window, the session and its work stay. Its worker takes the next queued PR at once. The paused
row says "paused at 19:12 · goes on next, in its own session" in amber, with Resume and Stop; its card "Paused · goes
on next" with Go first and Stop. Once what took its worker has started (or needed no review), it goes on first at the
next worker of its queue that comes free. It also goes on at Resume (pr-watch types "continue" into it). It never goes
on in the worker its own pause freed. A PR you send to the front after its pause (or its Resume) goes before it, and
still asks. Paused by hand with nothing queued, its worker stays free and it waits for Resume or the next review of
its queue to end. No Pause while a review may wait at a question (Esc would answer it). Paused time does not count
toward its time limit. On others' PRs its lock stays, saying "paused: another review went first" (or "paused: its
worker was freed by hand"), so nothing merges half-reviewed. Only a press pauses; an event never does. Every mark of
the queue's rows (place, spinner, pause) sits in one 18 px column, centered both ways. The pause mark is two bars, 10
× 12 px, in amber. The page grows by about 10 KB (the row and question modules, their style and words).
tests/architecture.json's dashboard_bytes raised. Why: the maintainer: "moving an item higher in the review queue
should pause the currently running worker and start a new worker for the higher item", then "if a job in the queue has
no free worker to pick it up, and automatically it started reviewing a less important PR, and I have a more urgent PR
to review, should I say 'sorry, my app decided that it is not your turn'", "we could also have a dialog providing
options of handling this situation, for example pause or increase worker by 1" and "now that we can do it, I think a
button somewhere in the queue on the job should be there, for pause". The rule of the working hours, "what you press
runs now", goes for work already running. Look: ~/.pr-watch-dev/mockups/specs/workers8-accepted.png, columns 3 ("lgtm") and 4 ("I like it").
Then (2026-12-18, the dev chat added this) the card says neither "you sent it to the front" nor "Pausing after its step". Review now and
Go first are one press and one order, and the row says "Review now"; a pause lands at the press. Each pass has a folder of its
own, so no pass waits for another one in a folder.
