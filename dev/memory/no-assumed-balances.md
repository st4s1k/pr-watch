---
name: no-assumed-balances
description: "never state or build on a credit total or balance that was not read; say \"unknown\" and point to where it shows"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 4f60d426-8225-4f96-80e6-323c945be865
  modified: 2026-10-24T21:33:53.679Z
---

Never assume a credit's total or remaining balance (API credit, cloud credit, usage credits). If it was not read from
its source this turn, say it is unknown and point to the page that shows it (Console Billing, claude.ai settings).
Never write an assumed figure into items, rows or charts ("left of $200").

**Why:** the maintainer, 2026-10-25, after I proposed "$196.60 left of $200": "never assume the credit total balance if
you don't know", with the Console's real "Remaining balance $132.51 of $200.00" (I had guessed $3.40 spent).

**How to apply:** numbers on spend come only from what this Mac counted (each session's total_cost_usd) or a screenshot
or page the maintainer gives, with its time. Related: [[api-credit-runners]], [[cloud-credits-unusable]].
