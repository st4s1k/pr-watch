---
name: machine-always-moves
description: "Every state of the PR Watch state machine moves towards something; a card that does not move is a bug to fix in the app, never a step for the maintainer"
metadata:
  type: feedback
---

The state machine always moves towards something. A card that sits still means something is wrong, and that is fixed in the app. The maintainer, 2026-11-11 17:14: "remember state machine always moves towards something, if it doesn't, something is wrong and has to be fixed".

**Why:** orders #195 sat in Behind main on 2026-11-11. The app's own fix session waited for the rebase, and the rebase was refused because that session sat in the folder. Nothing flagged it.

**How to apply:** for each state, name who makes the next move and what starts it. When two wait on each other, that is the bug. Do not answer a stuck card with "press this" alone, find why the app did not move it ([[plan-by-owner]], [[checks]]).

- When a dig or report says nothing moved for over an hour, check the runners at once (tmux, the last build line in dev/state/queue.log). On 2026-11-14 the runners stopped at 10:33 after a code change and nobody saw it until a dig at 12:14.
