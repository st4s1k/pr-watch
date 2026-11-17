---
name: the-move-to-rust-copies-the-old-app-first-then
date: 2026-11-03
section: how-we-build
state: in force
---

# The move to Rust copies the old app first, then improves (2026-11-03).

Rust does what the old Python app did,
no more and no less, before anything is made better. Where the two differ, the old app wins, unless a decision
here records the Rust way. A better way is its own item after the copy. The parity check runs both apps on the same
scenarios once. It compares everything people see, both ways. Queue item rust-parity-run-both does it, in place of
parity check parts 3 and 4. Why: the check went piece by piece, and on 2026-11-03 Rust showed a teammate's PR In review,
which the old app never did (not-reviewed-pr-quiet). The maintainer: "there are rules of refactoring, and migrating
to another language is no different, first you copy the logic without extra effort, and then you improve piece by
piece".
Then (2026-11-03, 22:30): no comfort work until the port works as before. Every lane builds only the copy and what
speeds it up, such as fewer failed checks or a faster check. The devboard's comfort items wait in the queue's
`later/`. The runner does not group items by shared files. The time goes into the check, and the check ignores
files. A pair fails its check 58 times in 100, one item 35. Overlap is folded by hand at queue time, with
`run-queue.sh overlap` (queue-overlap-command). Why: the maintainer, 2026-11-03: "let's stop all quality of life
improvements and focus on porting well remaining code to rust fully, so that it works as before", then "this is
not qol, this is productivity and speed", then quiz picks. Fix the repeat failures first, build the small overlap
command, and run only speed items in tools.
Then (2026-11-03, 22:40), on tools-check-flakes, the runner reruns a failed check part once before it starts a fix
session or parks. A test that passes on the rerun is written to flaky.log and the item is not parked (tools item
check-reruns-failed-parts-once). Quiz picks: "Rerun once"; "Only name them" (flaky runner tests are named in
flaky.log, no bug item each); "Yes, after the rerun" (unpark progress-in-rust once the rerun ships). It speeds up the
port, so it is not comfort work.
Then (2026-11-03, 22:49), on stacked-pr-after-merge, quiz picks: "Stay to last part". A VIP mark stays until an
item's last part ships (tools item vip-stays-to-last-part). "Also when it stays". Rust retargets a stacked child PR
onto main when its base PR merged, even when the base branch still exists on origin. It is folded into
rust-parity-rebase-extras part 3, with a test for a base branch that survives the squash merge. "Copy the old hold". A
review does not approve a PR GitHub calls conflicting, as the old app held it, bin/watch-prs.py:774-786 and :890
(rust-parity-review-holds-conflicting). Ask (a), start-pass and self-start print the mergeable state: "not in the old
app, so it goes to dev/queue/later/ as comfort work" (rust-start-pass-prints-mergeable-state).
Then (2026-11-04, 21:09), from comfort-in-running-lanes. While the Rust lane has items, queue-add refuses a tools or
app item with neither a "Speeds:" line nor "Placed: last". Comfort goes to `later/` with "Placed: last", and
`--force` skips the check, as the runners' own adds use it (tools item queue-add-comfort-to-later). Why: comfort
items went into tools twice on 2026-11-04, and their kind does not tell comfort from speed. The maintainer said yes.
Then (2026-11-06, 13:55, from review-card-look). One exception to the hold. The running review card's look A2
(review-card-look-a2, chosen 2026-10-26) builds now, after the card's data fix 6b0c89bbe. Why: the maintainer
called the card "not polished/beautiful" on 2026-11-06. Quiz pick "Build A2 now".
Then (2026-11-07, 01:47). The port works as before. The parity run (4a5cf70, 2026-11-06) found eight differences. Seven
are built. The eighth is settled as the Rust way, above under "Behind main is the app's rebase". So the 2026-11-03 hold
on comfort work ends by its own words. Later items may come back, and the groom decides the order (queue-groom).
Then (2026-11-07): the hold has ended, so queue-add asks for no "Speeds:" line and comfort no longer goes to
`later/` by default. Was: the 2026-11-04 21:09 rule, a refusal of a tools or app item with neither "Speeds:" nor
"Placed: last" while the Rust lane has items.
