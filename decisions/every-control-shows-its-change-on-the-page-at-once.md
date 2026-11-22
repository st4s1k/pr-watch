---
name: every-control-shows-its-change-on-the-page-at-once
date: 2026-09-29
section: product
state: in force
---

# Every control shows its change on the page at once; Power on, an interval picked in Manual and Automatic review turned on start a check at once, as Check now does

(also outside the working hours). Manual: Power on starts none. The server's answer
carries the state after the change.
Why: the maintainer: "I press resume, nothing happens ... and then it's resumed" (said of Resume, which is gone);
the next check would have come an interval after the last one.
Then (2026-11-22): Automatic review turned on, for all or for one repo, starts a check at once too. The repo's open PRs
are queued now. The loop asks for the check when a repo joins the set Automatic review takes. It does not matter who
switched it, be it the page, the window, `prw auto-review-on`, a Settings save or a hand edit. Manual and shut down
start none, as with Power on, and the next Check now queues them. Why: part 10 of the egui window item. A repo
switched on waited for the next check, which in Manual never came by itself.
