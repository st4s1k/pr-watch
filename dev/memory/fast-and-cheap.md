---
name: fast-and-cheap
description: "PR Watch is not production code: take risks, cheapest path, no trial periods/timers/crons; code written clean the first time; never delete a wanted capability for want of load"
metadata:
  type: feedback
---

Build fast + cheap, take risks: no days-long side-by-side runs, no safety gates/extra checks unless asked, fix forward. Offer the cheapest path first, name the risk in 1 line. A test a build needs for its own change still counts. 1-pass run of every line people see vs the old app = cheap enough (5 live bugs sat on lines a code-only check marked done, 2026-11-03). No timers, crons, holds for a "not before" date: queue it last, usage gate paces it (2026-11-08 effort-trial).
Why: 2026-10-30 a 3-working-day run beside the old app was turned down: not production code, so go forward fast, take the risk, as cheap as possible.
Clean first time (DECISIONS "New code is written clean the first time", 2026-11-24): few trials/gates, never dirty code: agents copy surrounding code, dirty spreads faster than Refactor lane cleans. Build brief asks for clean code. Replaces 2026-11-22's ship dirty first, refactor later.
A wanted capability is never deleted for want of load/usage: queue it, gate + pause pace it. 2026-11-22 I deleted "The Tools lane runs any count of builders" as waiting for spare load; the ability was still wanted, w/o an Add builder button that is always disabled; back in tools lane.
