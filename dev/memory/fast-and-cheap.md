---
name: fast-and-cheap
description: "PR Watch is not production code: take risks, cheapest path, no trial periods or timers; a one-pass run of what people see is fine"
metadata:
  type: feedback
---

Build fast and cheap and take risks. No days-long side-by-side runs, no safety gates or extra checks unless asked. Fix forward. Offer the cheapest path first and name the risk in one line. A test a build needs for its own change still counts. A one-pass run of every line people see against the old app is cheap enough. Five live bugs sat on lines a code-only check marked done (2026-11-03).

No timers, crons or holds for a "not before" date. Queue it last and let the usage gate pace it (2026-11-08 effort-trial).

**Why:** 2026-10-30 refusing a 3-working-day run beside the old app, "this is not production code, we are taking risks and moving fast and forward as cheap as possible". 2026-11-08 "no need for crons".

Ship first, dirty, then refactor: a build lands the feature, and the Refactor lane later improves speed and applies Rust best practices where they are missing (DECISIONS "The Refactor lane makes the code better and changes no behaviour"). So a build brief does not ask for polish beyond its own tests. The maintainer, 2026-11-22: "we ship first dirty, then refactor, that's why we have the refactor lane".

A capability the maintainer wants is never deleted for want of load or usage: queue it, and the gate and the pause pace it. 2026-11-22, after I deleted "The Tools lane runs any count of builders" as waiting for spare load: "I still wanted the tools lane to allow multiple builders, I want that ability, I don't need a perpetually disabled add builder button". It is back in the tools lane.
