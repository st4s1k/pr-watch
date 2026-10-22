---
name: usage-conservative
description: "Keep Claude usage down on pr-watch work: the pacing gate (on; points read live from state/gate.json, 21 % since 2026-10-09 01:37; no pause in the last 12 h), short sessions; Opus only"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 7a62e93f-ecd4-49db-8b50-81930dd27c30
  modified: 2026-10-09T10:01:07.892Z
---

Keep usage conservative on pr-watch work:
- The pacing gate (`run-queue.sh usage --gate`, was usage/usage.py, shipped 2026-10-07 4fa9e78; `state/gate.json` {"on": true, "points": 0}
  since 17:40 that day, the maintainer: "yes, set the gate on with points 0"; the file read {"points": 21} at
  2026-10-09 01:37, set from the board's ▲▼ box; always read the file, never this note, for the current points.
  Mistake 2026-10-09: I told the maintainer builds broke the gate from this note's old 0; they hadn't. The switch
  went off at 2026-10-09 11:10 (not by me); the maintainer kept it off: "it's friday, let's ship as much as
  possible today". Leave it off until they say; ask before the weekend if the week runs low): a build starts only while the week used
  is at or under the pace line plus `points`; the line runs from the week's start, or from a refill (Full reset:
  state/usage-refill.json) to the weekly reset; no pause in the last 12 h before the reset. The old "off from 100 −
  points % used" release is gone (it let the runners burn the week by Wednesday). Why the numbers: a week is about
  900 M units; the maintainer uses 8-9 % a working day (15-25 % heavy), PR Watch's reviews 1-4 %, the runners flat out
  23-26 % a day, so the runners can have about 40 % of a week. Measured 2026-10-15 from 6 weeks of logs: the maintainer's job work
  (implement, review, PR Watch's sessions) 37-46 % a full week, 7.6 % a work day on average, 15 % at most; they pay
  the plan themselves, so the numbers are for their own budgeting. The one-time Full reset was used 2026-10-07 17:36.
  Report each shipped build's cost with `run-queue.sh buildcost <stamp>`.
- The maintainer's reserve: about 20 % of a week for their own work, counted per work day left before the weekly
  reset (Mon 07:59), from their real daily use (8-9 %), not per calendar day: weekends need none. The maintainer
  2026-10-15: "depends on daily usage, 20 % for work days ... decide and apply". That Thursday 16:17 at 79 %: 12 %
  kept (the evening and Friday), the runners resumed to an 88 % line, an hourly session cron pausing them at 87 %.
- Builds: the queue runner (`dev/run-queue.sh`), one fresh session per item; workflows off since
  2026-10-07 ([[workflows-trial]]); everything on Opus ([[opus-only]]).
- A new session every 2–3 queue items: WORK.md carries the state; long sessions reread a big context every reply.
- Say every usage number in %, never bare "points" or "3 ahead". The maintainer 2026-10-05: "6 ahead is unclear in
  what units, let it say 6% if it is percent ... I hoped we operate with the same units of measure".
- Report the week only, never the 5-hour window. The maintainer 2026-10-04: "I don't even care about session limits
  anymore, they never get used up, weekly is too low". The weekly limit is the one that binds; run-queue.sh progress prints
  only it. On Max 20x (upgraded from 5x, which was "more balanced"): a full 5-hour window is about 18 % of the week.
- Before a limit or a pause, WORK.md's In progress says exactly where things are. `autoContinueAtUsageLimit` is on in
  ~/.claude/settings.json, so a session that hits a limit continues after the reset.

**Why:** on 2026-09-28 the maintainer asked to be "more conservative on the token usage" and to have usage watched
"automatically ... to optimize work to last and not be wasteful". /usage showed 50 % of the week from workflow
subagents, 83 % from sessions open 8+ hours, 57 % at >150k context; pr-watch development was 33 % of a week.

**How to apply:** Claude Code exposes no usage numbers to the agent; run-queue.sh usage is the meter (recalibrate when the
maintainer pastes /usage). See [[machine-load-limits]] and [[autonomous-queue-work]].
