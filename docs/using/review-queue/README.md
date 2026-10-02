# Review queue

What reviews next, and in which order. Reviews run one at a time; look here to know when yours starts.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The review queue: a PR sent by Review now first, then a new PR, then your own in private](review-queue.png)

The **Review queue** panel, above Repos.

- First the pass running now: its step and since when.
- Then the queued PRs in the order they start, numbered, each with why it is there or what it waits for ("Review
  now", "New PR by Lena Kim", "waits for its author until 15:40", "starts at 08:00", "private").
- A click on a row goes to its card, on its repo's tab or My PRs when the tab you are on does not show it.
- With a daily limit set: "4 of 10 passes today". With nothing running or waiting: "Nothing queued".

## The automatic order

- **Review now** and **Go first** first, in the order you pressed them.
- Then a PR that waited `auto_review.max_wait` (15 min) goes ahead of smaller ones, oldest first; its card says
  *"waited 18 min, goes first"*.
- Then smallest first. A retry after its time limit goes last.
- Your own PRs (private reviews) always after the others' PRs.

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
