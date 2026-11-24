---
name: source-order
description: "Which usage source runs first — Antigravity, then subscription, API credit last; back to Antigravity when it resets"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c233130b-8595-4f28-af3a-738c5c05cfe2
  modified: 2026-11-22T15:22:42.376Z
---

Order for every session: Antigravity (Claude, then Neon, then Argon) > subscription > API credit. Each pool runs to 0 %. A session goes back to Antigravity as soon as a pool resets (five-hour or weekly). The subscription is stretched over its week (gate mode share).

**Why:** the maintainer, 2026-11-22: Antigravity resets weekly and every five hours, so unused quota is lost. The subscription should last as long as possible. The API credit is a $200 gift that comes once a month with the Ultra plan, so it is the last resort. Neon is new, cheaper, and beats the Anthropic models at some work.

**How to apply:** never put the API credit before the subscription, or the subscription before Antigravity, in ~/.pr-watch-dev/state/sources.json. Any new source or rule should optimize the three together toward this goal. See [[usage]].
