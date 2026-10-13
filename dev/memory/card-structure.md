---
name: card-structure
description: "PR Watch UI rule from the #90 card (2026-10-08): state sentence first, owner per open item, folds visibly clickable, never hide the control that fixes a wrong guess"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 56b020a5-3588-498d-b310-c764e6f644d6
  modified: 2026-10-08T12:35:15.424Z
---

On #90's card the maintainer said "invisible spoilers, a lot of information, no structure" and "nice UX/UI gj
(sarcasm)" (no "Tell another session…" when PR Watch picked the wrong session). Then "consolidate card structure
with other UI work in the queue, make sure you're on the same page".

**Why:** the card showed six equal-weight status lines and grey folds, and never said what it waits for or on whom.
Its only fix for a wrong guess was hidden.

**How to apply:** any UI item: one sentence first (what it waits for, on whom), then who owns each open item, then
the details behind a blue › with words; nothing grey is clickable; the control that corrects PR Watch's guess is
always there. Check every mockup against look A ([[look-direction]]) and the queued UI items before queueing.
Built into "One look across the app" (mockups/card-structure). Related: [[preview-before-visual-builds]].

2026-10-09, "it is unclear where what starts, a bit of a jumble": opened card = named parts (Open, Session, Checks,
Merge, Review) in a muted left column, split by space not lines, on its own darker flat surface, a › on every row
(specs/mycard-parts.md, queued). Show a mockup with several cards, opened and closed, not one card alone.
