---
name: an-item-s-cost-estimate-comes-from-what-whole-items-of
date: 2026-12-01
section: how-we-build
state: in force
---

# An item's cost estimate comes from what whole items of its size cost (2026-12-01).

Each item has one row in `state/item-costs.json`. It holds the estimate from the item's first session and the real
cost at shipping. The real cost counts each plan, build, review, fix and rebase session once.
The estimate for a size is the middle of the last 10 whole items of that size and kind. Else it is that size, else all.
With none yet, it is the middle of the finished builds (see "By size has a Plan row and a Build row (2026-11-01)").
The Lanes card opens with a small table over the items shipped in the last 14 days. Its columns are Size, Items,
Estimate and Real. A split item in a lane's sum counts once. One being built counts nothing.
The maintainer, 2026-12-01, said: "gotta check if it's right somehow afterwards and improve estimations somehow if wrong".

Then (2026-12-04). Under 5 shipped items of a size, the estimate is the larger of its old value and the real middle of the size. A build alone costs less than a whole item, and the code has no size step.
