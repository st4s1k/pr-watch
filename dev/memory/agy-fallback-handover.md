---
name: agy-fallback-handover
description: "Claude week runs out → agy goes on: gate set to whole on 2026-12-04; keep ~/.pr-watch-dev/topics/handover-agy.md current, one command starts agy on it"
metadata:
  type: feedback
---

On 2026-12-04 the maintainer said "forget the gate, I still have agy just in case", then "just have some instructions prepared before week usage ends and a simple way to handover it to agy". The usage gate was set to `whole` that evening (builds never wait for the Claude week).

**Why:** agy (Google AI Ultra 20x) is the fallback, so holding builds to save the Claude week buys nothing ([[claude-plan-ends]]).

**How to apply:**
- Keep `~/.pr-watch-dev/topics/handover-agy.md` current: its open steps in order, no company data, the start command at its top. Update it when a step lands or a new one comes, and always before the week nears 100 %.
- Root `AGENTS.md` item 8 points agy at it. The start command is `cd ~/Workspace/pr-watch && agy -i "Read ~/.pr-watch-dev/topics/handover-agy.md, then continue from its first open step."`.
- The deeper guide is `dev/specs/agy-compat.md` section 6.
- Leave the gate as the maintainer set it ([[usage]]).
