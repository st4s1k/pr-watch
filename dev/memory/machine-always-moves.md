---
name: machine-always-moves
description: "Every PR Watch state moves toward something; a card that doesn't move = app bug to fix, never a step for the maintainer; nothing moved >1 h → check runners"
metadata:
  type: feedback
---

State machine always moves toward something; a still card = something wrong, fixed in the app (2026-11-11).
Why: a job PR sat in Behind main 2026-11-11: app's fix session waited for the rebase, rebase refused b/c that session sat in the folder; nothing flagged it.
How: per state name who makes the next move + what starts it; 2 waiting on each other = the bug. Never answer a stuck card w/ "press this" alone: find why the app didn't move it ([[plan-by-owner]], [[checks]]).
- Nothing moved > 1 h → check runners at once: their sessions + last build line in ~/.pr-watch-dev/state/queue.log. 2026-11-14 runners stopped after a code change, unseen for 100 min until a dig.
