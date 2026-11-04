# Review queue

What reviews next, and in which order, and how many workers review side by side; look here to know when yours starts.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The review queue: a PR sent by Review now first, then a new PR, then your own in private](review-queue.png)

The **Review queue** panel, above Repos. Two queues: **PR reviews** (other people's PRs) and **My PRs** (private
reviews of yours). Each has its own workers: one worker is one PR's whole review flow (its review, fix, conflict and check
sessions). A finished review left open for questions holds none.

- **Workers**: on each queue's head, **−** the number **+**, then "workers" and how many are busy. **+** adds one,
  **−** takes one away, 1 to 8, default 1; at an end it is greyed and its hover says why. More workers: more
  reviews done in the same time, and more usage at the same time. **+** asks first
  ("Add another PR-review worker?", Cancel or Add a worker); after a yes it asks again only after 1 day, then 1
  week, then 4 weeks. Past 4 it asks every time and says how much memory each review of that queue took on this
  Mac. **−** never asks and stops nothing that runs. The same in ⚙ Settings → Reviews.
- A queued PR starts at once while its queue has a free worker: the check starts it right after it read its repo
  (not at the end of the whole check), and between two checks the next tick (every 10 s) starts the next one when a
  pass ends, a Stop or a time limit frees a worker. With every worker busy it waits, and its card has **Go first**.
- In each queue, first the passes running now: their step and since when. A private review has no steps: it says
  "starting" only until it has read the PR. Each mark (place, spinner, pause) sits in one column, centered.
- **Pause**, on a running row (and the menu-bar panel's): pr-watch presses Esc in that review's session, as you
  would, and keeps the session and its window; its worker takes the next queued PR at once. Never during the
  review's own start or end step: it pauses right after it; none while it may wait at a question (answer it first).
  The paused row, after the running ones, says *"paused at 19:12 · goes on next, in its own session"* in amber, with
  **Resume** and **Stop**. Once the PR that took its worker has started, it goes on first at the next worker that
  comes free (pr-watch types "continue" into it, its work kept); with nothing queued its worker stays free and it
  waits for **Resume**, or for the next review of its queue to end. **Resume** puts it first and starts it now with a
  free worker; a PR you send to the front after the pause goes before it. Paused time does not count toward its
  time limit. On someone else's PR its "reviewing" lock stays on
  GitHub, saying "paused: another review went first" (paused by the question below) or "paused: its worker was freed
  by hand" (Pause on its row), so nothing merges half-reviewed. Only a press pauses; an event never does.
- **When every worker is busy** and you send a PR to the front (**Go first**, **Review now**, a drag to the top,
  **Resume**), the page asks: *"All 2 PR-review workers are busy. Start web #78 now?"*, with **Pause** *the review
  that started by itself last* **and start it** (when you asked for every one that runs: the one you asked for
  first), **Add another worker and start it** (the raise **+** asks for; past 4 it still says what each review takes),
  or **Wait at the front** (Cancel too). **Do this every time** keeps the answer: ⚙ Settings → Reviews, *When every
  worker is busy*, changes it back to Ask each time. The panel asks in its rows.
- Then the queued PRs in the order they start, numbered, each with why it is there or what it waits for ("Review
  now", "New PR by Lena Kim", "waits for its author until 15:40", "starts at 08:00", "private").
- A push to the code a running review already reads is not shown again; it runs only if that review ends by itself
  with nothing recorded (a Stop takes it off too). A newer push shows as a grey "Next: review again, after this pass" line under the PR's row.
- A PR has one row. A job that waits behind it is a grey line under its row: "Next: failing checks investigation,
  after this pass", "Next: conflict suggestions, after this pass" or "Next: review again, after this pass". The numbers
  count PRs. A short pass on a PR with no other row has its own row after the reviews of its queue: "conflict with
  main: suggestions" or "failing checks: an investigation" while it waits, "Suggesting how to resolve its conflicts"
  or "Investigating its failing checks" while it runs. A job under a row keeps its turn and has no buttons of its
  own: it cannot be dragged, and Go first does not move it. The menu-bar panel does the same: one row per PR, the
  job behind it named in the row's tooltip. A short pass waits for an earlier pass's window only while someone has it
  open or it owes your session an answer; an idle one closes for it.
- A click on a row goes to its card, on its repo's tab or My PRs when the tab you are on does not show it.
- With a daily limit set: "4 of 10 passes today" (both queues count). A queue with nothing running or waiting:
  "Nothing queued".
- Each pass works in a folder of its own (a worktree of pr-watch's copy of the repo), at the PR's head. A repo with
  its own local folder (Repos & rules) takes one pass at a time there; its other PRs wait, other repos go on.

## The automatic order

- A paused review whose turn came (a worker came free after its pause, or you pressed Resume) goes on first.
- **Review now** and **Go first** first, in the order you pressed them.
- Then a PR that waited `auto_review.max_wait` (15 min) goes ahead of smaller ones, oldest first; its card says
  *"waited 18 min, goes first"*.
- Then smallest first. A retry after its time limit goes last.
- Each queue in its own order: a private review never waits for someone else's PR, nor the other way round. A
  card says its place in its own queue: *"Queued · 2nd · 2 workers, both busy"*.

## Your own order

- Drag a queued row by its handle (⋮⋮, on hover), or use its **Move up** / **Move down** (Tab reaches them; on a
  phone they always show).
- The running pass does not move, and a private review stays among yours.
- The next pass is the first of your order. A PR that comes in later goes after the ones you placed; **Review now**
  and **Go first** still go to the very front.
- A row that cannot start yet (it waits for its author) shows "–" in place of its number.
- **Reset to automatic order**, under the queue, goes back.
- The menu-bar panel's queued list has the same handle and buttons. In a terminal:
  `pr-watch-ctl.sh queue-order <repo> <pr> ...` (`reset`: the automatic order).
