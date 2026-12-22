---
name: every-control-shows-its-change-on-the-page-at-once
date: 2026-09-29
section: product
state: in force
---

# Every control shows its change on the page at once; Power on, an interval picked in Manual and Automatic review turned on start a check at once, as Check now does

(also outside the working hours). Manual: Power on starts none. The server's answer
carries the state after the change.
Why: after pressing Resume (now removed), the maintainer saw no immediate change on the page because the next check waited a full interval.
Then (2026-11-22): Automatic review turned on, for all or for one repo, starts a check at once too. The repo's open PRs
are queued now. The loop asks for the check when a repo joins the set Automatic review takes. It does not matter who
switched it, be it the page, the window, `prw auto-review-on`, a Settings save or a hand edit. Manual and shut down
start none, as with Power on, and the next Check now queues them. Why: part 10 of the egui window item. A repo
switched on waited for the next check, which in Manual never came by itself.
Then (2026-12-22): **Try the merge again** starts a check at once too, also outside the working hours and in Manual. While
PR Watch is shut down it starts none, and its answer names what starts the merge. That is Power on, or in Manual the
next Check now after it. A pressed PR left behind a merge of its repo gets one more check. A PR that waits starts none, so
the checks end. A press merges only on a read of the PR that is not older than the press. Why: the press only moved the PR to Merging, and the merge waited up to an hour, or in Manual until
Check now.
