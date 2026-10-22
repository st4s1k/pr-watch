---
name: plan-build-split-check
description: "Plan/build split (Opus plans, Sonnet builds) queued 2026-10-15 in the tools queue; a week after it ships, compare and report in %"
metadata:
  node_type: memory
  type: project
  originSessionId: 1b887bc6-354f-4ae1-a847-e3310d56e080
  modified: 2026-10-15T18:41:38.264Z
---

The plan/build split was queued 2026-10-15 in the tools queue (dev/inbox/tools/01-plan-build-split.item, pinned first, spec
dev/specs/plan-build-split.md): each runner plans on Opus and builds on Sonnet, effort by size (S medium, else high),
the review of M+ items on Opus high, one retry on Opus high after a failed build or fix.

**Why:** the maintainer, 2026-10-15: "I want you to optimize cause those lower models can be good with a good plan,
and faster and cheaper", "yes queue what you wrote higher", "choose apropriate efforts plz".

**How to apply:** once it ships, let it run a week, then compare against the week before: cost per item
(run-queue.sh buildcost, plan sessions included), time per item, parks and stops. Report to the maintainer in %.
Related: [[opus-only]], [[usage-conservative]].
