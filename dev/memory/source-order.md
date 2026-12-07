---
name: source-order
description: "Which usage source runs first: the Sources card's Plan and Build lists are the maintainer's to set; since 2026-12-07 the Claude subscription is first in both"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c233130b-8595-4f28-af3a-738c5c05cfe2
  modified: 2026-12-07T11:15:00.000Z
---

Since 2026-12-07 about 13:08 both lists on the devboard's Sources card (Plan and Build) start with the Claude subscription. Then Antigravity Claude subscription, Antigravity Gemini subscription, Claude API credit, Antigravity Claude API and Antigravity Gemini API. The maintainer moved it there themselves. Each pool runs to 0 %, and a used-up or switched-off source is skipped.

**Why:** the maintainer, 2026-12-07, after asking why builds ran on Antigravity Gemini: "right, I moved claude subscription to the top". The Claude plan ends 2026-12-22 ([[claude-plan-ends]]). Until then, the order of 2026-11-22 put Antigravity first, because its quota resets weekly and every five hours, and unused quota is lost. The API credit is a monthly $200 gift with the Ultra plan, so it stays a late step.

**How to apply:** the order is the maintainer's, set on the Sources card and kept in ~/.pr-watch-dev/state/sources.json. Never reorder it myself. Before saying which source runs, read sources.json and the notes on the Sources card. "Antigravity Claude subscription" is the Claude pool in the Google plan, not Claude Code. A toggle that makes Build follow Plan waits for its mockup (2026-12-07). See [[usage]].
