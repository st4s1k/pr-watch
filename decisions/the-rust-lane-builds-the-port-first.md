---
name: the-rust-lane-builds-the-port-first
date: 2026-11-04
section: how-we-build
state: retired
---

# (Retired 2026-11-08) The Rust lane builds the port first (2026-11-04).

The Rust lane is now the Refactor lane, below. The four new things in the Rust lane wait in `later/rust/`
until the 52 parity items are done. The four are jira-worklog-auto, prw-jira-assign-and-mention, review-steps-as-rows and
session-names-widest-scope-first. Bugs stay in the lane. rust-lane-two-builders is VIP in tools. Why: the lane's 74 items took roughly 7 days at 10 a day. The maintainer noted that was twice as long as hoped, yet confirmed keeping bugs in the lane.
Then (2026-11-05), quiz pick "15 folds". The lane's items that touch the same code are folded, 2 to 4 per fold. 45
items become 15 folds, and the lane holds 43 items in place of 73. Each part folded in saves a check of about 21
minutes. A fold may fail its check more often, about 82 times in 100 at 4 parts, and still needs fewer checks than
its parts alone. A fold of bugs keeps the kind bug, so its bugs ship as soon as before. Why: on 2026-11-05, the maintainer asked to group Rust queue items into larger batches.
Then (2026-11-05 02:57), quiz picks "Yes, all" and "XL for big folds". More joins take the lane to about 33 items. A
fold of 5 parts, or with 3 or more M parts, is XL and builds at Sonnet xhigh. XL waits behind the L items in L's turn.
This replaces "Its size stays L" in "A fold is built whole". Why: on 2026-11-05, the maintainer noted that XL size was defined but never used yet.
Then (2026-11-08): the port is done and the lane is the Refactor lane, below. Its port items left it.
