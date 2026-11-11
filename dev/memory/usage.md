---
name: usage
description: "Keeping Claude usage down: week only, in %, short sessions, the gate read live, the API credit for the runners until 2026-11-25, 2 Fable resets left until 2027-03-08"
metadata:
  type: feedback
---

## Usage

Keep usage conservative. The pacing gate is a mode on the dev board with its state in `dev/state/gate.json` (`mode`, `keep`, `keep_day`). Read it for the current setting, never a number from memory (2026-10-09). Whether it holds a build comes from `prw-dev run usage --gate` ([[talking-to-the-maintainer]]). Leave it as the maintainer set it.

- Say every number in %, never bare "points" (2026-10-05).
- Report the week only. The plan has no 5-hour limit since 2026-11-01. `run-queue.sh progress` prints only the week.
- The maintainer's reserve is a share of the week per work day left, set on the board ("kept for your own work"), not by a cron of mine.
- Antigravity sessions never count in the Claude week (2026-10-30).
- Quota left comes from the live quota read (the devboard tooltip), never a wait file in dev/state (2026-11-07, stale antigravity-gemini-until).
- A new session every 2-3 queue items. Topic files carry the state. `autoContinueAtUsageLimit` is on.
- Report a shipped build's cost with `run-queue.sh buildcost <stamp>`. The `get-usage` skill reads the account.

**Why:** 2026-09-28 "more conservative on token usage", 50 % of a week came from workflow subagents, 83 % from sessions open 8+ hours. The maintainer pays the plan themselves.

## API credit for the runners

The $200 is the Ultra plan's monthly API credit (invoice 22 Oct, expires 2026-11-25 UTC). It pays the runners while each runner's API credit switch is on (DECISIONS "Each runner picks one source"). When it runs out they fall back to the subscription by themselves. Credit builds do not count in the weekly numbers.

**Why:** 2026-10-24 "Now, until spent", the week was at 98.3 % and the credit expires.

**How:** the balance is only the Console billing page. This Mac's count in dev/state/api-credit.json misses spend (it said $137 spent when the Console showed it used up on 2026-11-01). Never state a balance not read this turn.

## Fable resets

2 free Fable resets left of 3, usable until 2027-03-08 (the maintainer, 2026-11-10). The first was used 2026-11-11 near 10:36, when Fable reached 100 % ("reached 100% fable, used one reset"). A reset gives back only the week's Fable share. Fable is for the hard work only (digs, reviews, max-effort topics); the runners stay as set. Fable has its own bar on the usage page of claude.ai, capped at 50 % of the week. Read 2026-11-10 17:39 from the maintainer's picture: week 38 %, Fable 27 % of its cap.

**How:** suggest pressing one only in a week near 100% where Fable used a big share. Never at 100% spent on other models.

This chat (pr-watch-dev) runs on Fable 5.2 at medium effort since 2026-11-10 16:16. The maintainer switched it, counting on the 3 resets.

## The runners are on Fable (2026-11-11)

Read 2026-11-11 01:46 from the maintainer's devboard picture: every runner and job (Features, Bugs, Tests, Tools, Refactor, Groom, Docs sweep, Doctors, Errors triage) plans and builds on Fable 5.2, source Subscription. Antigravity is out of quota until Fri 13 Nov 18:41. So the runners draw on the Fable bar day and night. "The runners stay as set" above no longer holds. Read the Settings table on the devboard before saying what the runners cost. `dev/state/sessions.json` showed source "antigravity" at the same time, so it is not the live source.

The mistake: at 01:45 I told the maintainer the night uses little Fable, from sessions.json and this note, without the devboard's table.
