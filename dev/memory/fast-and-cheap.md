---
name: fast-and-cheap
description: "PR Watch is not production code: take risks, cheapest path, no trial periods/timers/crons; code written clean the first time; never delete a wanted capability for want of load"
metadata:
  type: feedback
---

Build fast + cheap, take risks: no days-long side-by-side runs, no safety gates/extra checks unless asked, fix forward. Offer the cheapest path first, name the risk in 1 line. A test a build needs for its own change still counts. 1-pass run of every line people see vs the old app = cheap enough (5 live bugs sat on lines a code-only check marked done, 2026-11-03). No timers, crons, holds for a "not before" date: queue it last, usage gate paces it (2026-11-08 effort-trial).
Why: 2026-10-30 refusing a 3-working-day run beside the old app: "this is not production code, we are taking risks and moving fast and forward as cheap as possible". 2026-11-08 "no need for crons".
Clean first time (DECISIONS "New code is written clean the first time", 2026-11-24): few trials/gates, never dirty code: agents copy surrounding code, dirty spreads faster than Refactor lane cleans. Build brief asks for clean code. 2026-11-24 maintainer dropped 2026-11-22's "ship first dirty, then refactor".
A wanted capability is never deleted for want of load/usage: queue it, gate + pause pace it. 2026-11-22 after I deleted "The Tools lane runs any count of builders" as waiting for spare load: "I still wanted the tools lane to allow multiple builders, I want that ability, I don't need a perpetually disabled add builder button"; back in tools lane.
