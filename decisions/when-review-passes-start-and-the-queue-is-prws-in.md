---
name: when-review-passes-start-and-the-queue-is-prws-in
date: 2026-10-30
section: how-we-build
state: in force
---

# When review passes start, and the queue, is prw's, in `prw-reviews` (prw, 2026-10-30).

A PR of someone else that
is In review (its head not reviewed) gets a pass by itself. That needs the Automatic review switch and its repo's on
(`auto_review.on`, the repo's `auto_review`). It must also be no draft and within `auto_review.max_lines`, and a
worker of the queue must be free. It waits outside the working hours and past `auto_review.max_per_day` (counted on
the local day, at each start). Over the size it starts no pass and the card says why (`notStarted`). One pass per
head: a pass that was stopped or whose session ended is no try. It starts again by itself only for a new head. Review
now (also `prw review-now <repo> <pr>` and Go first) queues that PR at the front in press order, out of your order. It
works at any hour and also with nothing new, but within the size and daily limits. Over one of them it refuses with
the reason. Order: asked first, then yours (`prw queue-order <repo#pr> ...`, `--auto` to forget it), then the ones
that waited `auto_review.max_wait` (900 s), then the smallest. `auto_review.at_once.prs` workers run at once (1 to 8,
1 unless set); a raise answers `ask` and saves only with `ack`. A PR sent to the front of a full queue answers `busy`.
Its answer (`review-busy`: pause, add or wait) pauses the review that started by itself last, adds a worker, or waits.
`always` keeps it as `auto_review.when_busy`. The paused one goes on first once that PR started. Pause, Resume, Stop
and Close are the page's presses (`POST /api/action review-pause | review-resume | review-stop | review-close |
review-busy | queue-order | at-once | review-now`). One held record per pass. Each reason (hours, limit, pause) has
its since and until. The one that ends last is named on the card (`queued.held`, all in `queued.holds`). A Pause has
no end and wins. The pass table has `stop` (you) from Running and Paused, and `pause`/`resume` by you.
Why: the item "Reviews in prw" part 1, after the maintainer approved larger items without intermediate releases on 2026-10-30. The old `bin/reviews/` is 7,472 lines and why a pass waits was kept in five files. Known gaps: the usage and network holds
(prw does not read the plan's usage yet; the check loop pauses whole when GitHub is gone). Also the quiet time of a
raise and of an author at work, and the My PRs queue (part 3).
Then (2026-11-03): a pass stopped at its time limit is the one exception to "no try". It is tried once more by itself,
as "A pass stopped at its time limit is tried once more by itself" says. Was: a stopped pass is no try, and starts
again by itself only for a new head. Why: this entry had dropped that retry in the port; the older entry stands.
