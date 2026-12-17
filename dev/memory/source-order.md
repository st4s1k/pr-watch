---
name: source-order
description: "Usage source order: Sources card Plan + Build lists are the maintainer's, kept in state/sources.json; read it before saying which source runs; never reorder myself"
metadata:
  node_type: memory
  type: feedback
---

Order of the usage sources = the maintainer's, set on the devboard's Sources card (lists Plan, Build), kept in ~/.pr-watch-dev/state/sources.json; never reorder. Used-up/switched-off source skipped; a source at the gate's line waits, w/o fallback unless the Sources toggle is on (DECISIONS "The usage gate has three modes", 2026-12-15; before, each pool ran to 0 %). Antigravity stopping partway → the session goes on as Claude Code (2026-12-09).
Why: 2026-12-09 I said the Claude week room stops agents, from this note's old order; Antigravity had led both lists by then.
How: before saying which source runs or what the Claude week room limits: read sources.json, state/antigravity-*-until (epoch, `date -r`) and the last session lines in state/queue.log, never a note. The week room limits this chat's own agents + Claude fallbacks, not lanes on Antigravity. "Antigravity Claude subscription" = Claude pool in the Google plan, not Claude Code. A toggle making Build follow Plan waits for its mockup (2026-12-07).
Order history + the why of each change: `~/.pr-watch-dev/private/plans.md`. See [[usage]], [[claude-plan-ends]].
