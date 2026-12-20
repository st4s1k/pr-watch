---
name: a-review-approves-by-itself-only-when-approve-by
date: 2026-09-30
section: product
state: in force
---

# A review approves by itself only when Approve by itself is on; off by default.

Off: a pass with nothing
outstanding posts "Reviewed: nothing outstanding, ready for approval", end-pass refuses an approval, and the card
waits under Ready for your approval with Approve. Approve posts yours only at the reviewed head. Global, per repo
and per author, like every setting above.
Why: the maintainer wanted automatic approval to be toggleable, off by default, and configurable globally and per repo.
