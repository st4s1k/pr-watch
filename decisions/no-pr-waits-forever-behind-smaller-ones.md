---
name: no-pr-waits-forever-behind-smaller-ones
date: 2026-10-01
section: product
state: in force
---

# No PR waits forever behind smaller ones.

A PR in line for `auto_review.max_wait` (default 15 min; 0 means smallest
first only) goes ahead of the smaller ones, oldest first. Review now still goes before it, a retry after its time
limit still last. Its wait counts from its first time in line (a newer event does not reset it), and only while it
could start. Not outside the working hours, not while it waits for its author. Its card says "waited 18 min, goes
first". Why: the maintainer, on a 516-line PR in line for 28 min while a 15-line one and private reviews went ahead:
"this is waiting very long time".
