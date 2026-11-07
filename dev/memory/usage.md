---
name: usage
description: "Keeping Claude usage down: week only, in %, short sessions, the gate read from dev/state/gate.json, the API credit"
metadata:
  type: feedback
---

## Usage

Keep usage conservative on pr-watch work. The pacing gate is a mode on the dev board with its points in
`dev/state/gate.json` (`mode`, `points`, and the reserve for the maintainer's own work, `keep`/`keep_day`): always read
that file for the current setting, never a number from memory. A mistake of 2026-10-09: I told the maintainer builds
had broken the gate from a note's old 0; they hadn't. Leave the gate as the maintainer set it; ask before a weekend if
the week runs low.
- Say every usage number in %, never bare "points" or "3 ahead". The maintainer 2026-10-05: "6 ahead is unclear in
  what units, let it say 6% if it is percent ... I hoped we operate with the same units of measure".
- The plan has no 5-hour limit since 2026-11-01 (the maintainer: "there.s no more 5h session for my sub"; the plans page: Ultra, no 5-hour limit, 10x Pro a week, $200 a month in API credits). Only the week limits work.
- Report the week only, never the 5-hour window. The maintainer 2026-10-04: "I don't even care about session limits
  anymore, they never get used up, weekly is too low". `run-queue.sh progress` prints only the week.
- The maintainer's reserve: a share of the week kept for their own work, counted per work day left before the weekly
  reset, from their real daily use, not per calendar day (weekends need none). The maintainer 2026-10-15: "depends on
  daily usage, 20 % for work days ... decide and apply". It is set on the board ("kept for your own work"), not by an
  hourly cron of mine ("Use the existing controls").
- Antigravity sessions (a runner's source `antigravity`) never count in the Claude week: the gate is not asked for them
  and their builds add nothing to the others' room (the maintainer, 2026-10-30).
- A new session every 2-3 queue items: the open topic files in `dev/topics/` carry the state; long sessions reread a big context every reply.
- Before a limit or a pause, the topic file in dev/topics/ says exactly where things are.
  `autoContinueAtUsageLimit` is on in ~/.claude/settings.json, so a session that hits a limit continues after the reset.
- Report each shipped build's cost with `run-queue.sh buildcost <stamp>`; the `get-usage` skill reads the account's
  usage. Claude Code exposes no usage numbers to the agent itself.

**Why:** on 2026-09-28 the maintainer asked to be "more conservative on the token usage" and to have usage watched
"automatically ... to optimize work to last and not be wasteful". /usage showed 50 % of the week from workflow
subagents, 83 % from sessions open 8+ hours, 57 % at >150k context; pr-watch development was 33 % of a week.
Measured 2026-10-15 from 6 weeks of logs: the maintainer's job work (implement, review, PR Watch's sessions) 37-46 % of
a full week, 7.6 % a work day on average, 15 % at most; the runners flat out 23-26 % a day. They pay the plan
themselves, so the numbers are for their own budgeting.

## API credit for the runners

**The $200 is the Ultra plan's monthly API credit (Console invoice "API credit (Ultra)", 22 Oct, expiring 25 Nov); the next one most likely comes about 22 Nov.** **Used up (seen 2026-11-01 00:45, the Console billing page: -$0.23 unpaid), while this Mac's count in dev/state/api-credit.json said $137 of $200 spent: the local count misses spend (other sessions, other Macs). Only the Console page is the balance.**

A $200 Console API credit (granted 2026-10-22, expires 2026-11-25 UTC) pays the runners while each runner's API
credit switch is on (dev board; DECISIONS "Each runner picks one source"). When it really runs out, the
runners fall back to the subscription by themselves (dev/README.md, "The API credit"). The spend is counted by this Mac
in dev/state/api-credit.json; never state a balance that was not read this turn (see the talking note). Credit builds
do not count against the weekly usage numbers; the subscription stays for the maintainer's own sessions.

**Why:** 2026-10-24 the maintainer picked "Now, until spent": the subscription week was at 98.3 % and the credit expires
anyway. The 2026-10-22 "API credit used up" line was false (the credit was not granted yet): see DECISIONS.

How much is left comes from the live quota read (the devboard's quota tooltip), never from a wait file in dev/state.
On 2026-11-07 at 02:51 I said Argon was used up until Wed, because the file antigravity-gemini-until said so. The
tooltip showed 100 % left. The file was stale.
