---
name: machine-always-moves
description: "Every PR Watch state moves toward something; a card that doesn't move = app bug to fix, never a step for the maintainer; nothing moved >1 h → check runners"
metadata:
  type: feedback
---

State machine always moves toward something; a still card = something wrong, fixed in the app. 2026-11-11 17:14 "remember state machine always moves towards something, if it doesn't, something is wrong and has to be fixed".
Why: orders #195 sat in Behind main 2026-11-11: app's fix session waited for the rebase, rebase refused b/c that session sat in the folder; nothing flagged it.
How: per state name who makes the next move + what starts it; 2 waiting on each other = the bug. Never answer a stuck card w/ "press this" alone: find why the app didn't move it ([[plan-by-owner]], [[checks]]).
- Nothing moved > 1 h → check runners at once: tmux + last build line in ~/.pr-watch-dev/state/queue.log. 2026-11-14 runners stopped 10:33 after a code change, unseen until a dig at 12:14.
