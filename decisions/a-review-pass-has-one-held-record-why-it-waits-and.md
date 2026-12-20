---
name: a-review-pass-has-one-held-record-why-it-waits-and
date: 2026-10-29
section: how-we-build
state: in force
---

# A review pass has one held record: why it waits and until when (2026-10-29).

`background/held.json` keeps, per PR
(or for every pass), each reason (`limit`, `usage`; `network`, `hours`, `pause` follow) with its since and until. It
is written only by `bin/reviews/held.py`'s `hold()` and `end()`. Every reader asks `in_force()`: the hold that ends
last wins, so a pass waits for the last one and its card names that one. `usageheld.json` and `planlimit.json` are
folded in once and gone. Why: five files each kept a reason and an end. Two holds that ended at different times
started a pass early or named the wrong reason. On 2026-10-27, the maintainer asked to park it until the state machine's pause rule. Built in parts: the plan limit and the Usage tab's limits first.
