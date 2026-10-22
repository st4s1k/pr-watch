---
name: design-tokens
description: the maintainer wants shared design tokens and variables (type scale, colours, spacing) so a change is made once and stays consistent
metadata:
  type: feedback
---

The maintainer, 2026-10-22: "I like shared tokens and variables in design, easy to manage consistent changes" (after noticing the ticket card's font sizes differ from the rest of the app and its grey text is low contrast).

**Why:** cards that set their own sizes and greys drift apart; one shared set changes everywhere at once.

**How to apply:** in PR Watch's dashboard and the dev board, sizes, colours and spacing come from shared tokens (CSS variables per theme; one type scale: title, body, small); a component never sets its own font size or grey. Mockups and queued items name the tokens they use or add. Propose a guard test that fails on a raw size or colour outside the tokens. Related: [[look-direction]], [[calm-cards]], [[clean-code-owner]].

Recorded in DECISIONS.md (2026-10-22).
