---
name: usage
description: "Keeping Claude usage down: week only, in %, short sessions, the gate read live, the API credit used up 2026-11-14, the last Fable reset pressed 2026-11-12 17:59, none left, not everything on Fable"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 556d42d8-fe40-49d0-970e-d9748a1ca0a8
  modified: 2026-11-12T08:30:16.285Z
---

## Usage

Keep usage conservative. The pacing gate is a mode on the dev board with its state in `~/.pr-watch-dev/state/gate.json` (`mode`, `keep`, `keep_day`). Read it for the current setting, never a number from memory (2026-10-09). Whether it holds a build comes from `prw-dev run usage --gate` ([[talking-to-the-maintainer]]). Leave it as the maintainer set it.

- Say every number in %, never bare "points" (2026-10-05).
- Report the week only. The plan has no 5-hour limit since 2026-11-01. `prw-dev run progress` prints only the week.
- The maintainer's reserve is a share of the week per work day left, set on the board ("kept for your own work"), not by a cron of mine.
- Antigravity sessions never count in the Claude week (2026-10-30).
- A new session every 2-3 queue items. Topic files carry the state. `autoContinueAtUsageLimit` is on.
- Report a shipped build's cost with `prw-dev run buildcost <stamp>`. The `get-usage` skill reads the account.

**Why:** 2026-09-28 "more conservative on token usage", 50 % of a week came from workflow subagents, 83 % from sessions open 8+ hours. The maintainer pays the plan themselves.

## API credit for the runners

The $200 is the Ultra plan's monthly API credit (invoice 22 Oct, expires 2026-11-25 UTC). It pays the runners while each runner's API credit switch is on (DECISIONS "Each runner picks one source"). When it runs out they fall back to the subscription by themselves. Credit builds do not count in the weekly numbers.

Used up 2026-11-14 near 18:17, by the flow watch session ("API credit used up: back on the subscription"). The runners are on the subscription again, so their builds count in the week.

**Why:** 2026-10-24 "Now, until spent", the week was at 98.3 % and the credit expires.

**How:** the balance is only the Console billing page. This Mac's count in ~/.pr-watch-dev/state/api-credit.json misses spend (it said $137 spent when the Console showed it used up on 2026-11-01). Never state a balance not read this turn.

## Fable resets

2 free Fable resets left, read on the usage page 2026-11-11 21:29 ("Limit resets, 2 available", "All expire Mar 9, 2027, 9:59 AM GMT+2"). The page says a reset "refills your Fable allowance and gives back what Fable used on your weekly limit. It doesn't reset your whole week." Fable may use up to 50 % of the week. Counted before as 3 on 2026-11-10. The first was used 2026-11-11 near 10:36, when Fable reached 100 % ("reached 100% fable, used one reset"). The maintainer pressed a second one the same day near 21:14, yet the page still showed 2 left after it, so my count was off by one or that press cost none ("I've reset fable limits again"), after an evening of bug builds and sessions on Fable for orders #195. The second reset refilled the whole week, not only the Fable share: read live at 21:27, "2 % of the week (resets Mon 16 07:00) ... since the refill of Wed 21:16" (the maintainer, 21:27: "it just reset the whole week, even though it was supposed to reset only fable usage"). The page then said "Fresh week. 2% of your weekly limit used", Fable 4 %, both resetting Monday 7:00. Why the whole week refilled is not known. Fable is for the hard work only (digs, reviews, max-effort topics); the runners stay as set. Fable has its own bar on the usage page of claude.ai, capped at 50 % of the week. Read 2026-11-10 17:39 from the maintainer's picture: week 38 %, Fable 27 % of its cap.

A reset was pressed 2026-11-12 near 10:02 with Fable at 92 % ("I've reset fable at 92% fable usage"). The maintainer's picture at 10:02 showed All models 4 % used (resets Mon 06:59), Fable only 0 % (resets Mon 07:00), and one "Fable reset" card, "Expires Mar 9", "Not available right now. Try again in a minute." The picture shows no count. By the 2 read on 2026-11-11 21:29, 1 should be left, not read. It was not a whole-week reset (the maintainer, 2026-11-12 10:29: "I don't think it was a total reset, cause I've set fable everywhere, and when I reset weekly usage wasn't at 0% it was few precent"). The reset gave back what Fable used on the week, and nearly all of the week was Fable, so the week fell to the 4 % the other models used. The 2026-11-11 21:16 reset was different: the week then held 10 to 20 % or more of Opus use, and it still fell to 2 % (the maintainer, 2026-11-12 10:30: "yesterday I had mixed usage I'm sure, there where at least 10+ maybe 20+ percent opus"). So that one did refill the whole week, cause unknown, and today's did not.

One Fable reset is left, by the maintainer's word of 2026-11-12 17:20 ("last fable reset left"). Their picture then showed the week at 51 % and Fable at 92 %. It said "At this pace you'll run out Sunday night, before Monday's reset". Once that last reset is used, not everything runs on Fable 5.2 any more ("after that reset we go back to normal, not everything fable 5.2"). I read "normal" as Fable for the hard work only (digs, reviews, max-effort topics). The runners then run on their models of before 2026-11-10. The worker tabs fable-worker-1 to 5 go away with that reset (the maintainer, 2026-11-12 17:27: "and also fable workers will be gone after reset"). What takes their work is not said. I read it as the Agent tool again, with the agent files in `.claude/agents/` ([[machine-and-tools]], [[dev-chat-role]]).

The last reset was pressed 2026-11-12 near 17:59, with Fable at 99 % ("fable is at 99% resetting"). No Fable reset is left. From here Fable only plans, orchestrates and decides (2026-11-16, [[fable-role]]), and the worker tabs are gone; delegation is by the Agent tool ([[machine-and-tools]]). What the page showed after the press is not read.

**How:** count on no reset after that one. Once it is pressed, offer the switch back in one line, and send no brief to a worker tab before a look at ListAgents. The devboard's Settings table is the maintainer's to set.

**How:** suggest pressing one only in a week near 100% where Fable used a big share. Never at 100% spent on other models.

This chat (pr-watch-dev) runs on Fable 5.2 at medium effort since 2026-11-10 16:16. The maintainer switched it, counting on the 3 resets.

## The runners are on Fable (2026-11-11)

Read 2026-11-11 01:46 from the maintainer's devboard picture: every runner and job (Features, Bugs, Tests, Tools, Refactor, Groom, Docs sweep, Doctors, Errors triage) plans and builds on Fable 5.2, source Subscription. Antigravity is out of quota until Fri 13 Nov 18:41. So the runners draw on the Fable bar day and night. "The runners stay as set" above no longer holds. Read the Settings table on the devboard before saying what the runners cost. `~/.pr-watch-dev/state/sessions.json` showed source "antigravity" at the same time, so it is not the live source.

The mistake: at 01:45 I told the maintainer the night uses little Fable, from sessions.json and this note, without the devboard's table.

## Non-Fable use with Fable set everywhere (2026-11-12)

Two things still run on other models when the devboard's table says Fable everywhere. Each build of an M, L or XL item spawns one review subagent on Opus, high effort, by a rule of 2026-10-15 in `dev/runner/prompt.md:47` and `prompt-tools.md:49`. The devboard's table does not show it. `queue-add`'s overlap session runs on Sonnet, low (read 2026-11-12 11:31 from its own line). The maintainer saw the Opus review in a build's log at 11:33: "so this where non-fable usage comes from".

## Back off Fable (2026-11-12 18:05)

On the maintainer's word ("change devboard settings after fable reset") the dev chat set `~/.pr-watch-dev/state/sessions.json` back to the models of 2026-11-08 and 09 read from queue.log: every lane plans on Opus and builds on Sonnet; groom, docs sweep and errors triage on Opus. Efforts and sources unchanged. A build in flight keeps its model until it ends.

## Job sessions count on the week too (2026-11-18)

On 2026-11-18 between 01:50 and 02:24, the job session API-5673-orders used 4.4 % of the week with a fan-out of agents. Nothing paced it. On the maintainer's word, the dev chat asked it to run at most 2 agents at a time, on Sonnet. It agreed and slowed down.

**Why:** the maintainer, 02:31: "keep an eye on API-5673-orders it has a lot of agents running", then "maybe help it not get too crazy".

**How:** when the week jumps 2 % or more in 30 minutes, find the session with ListAgents and ask it to cap its agents. The job comes first, so never stop its work.

When the usage chart flatlines (Antigravity work, long test runs), lower "Ahead at most" (`prw-dev run gate-set '{"points":N}'`). The maintainer asked for this 2026-11-24, and that day it went from 14 to 10. Leave a buffer: never below the current lead plus 1 %, so one build still fits (the maintainer, 2026-11-24).

A cloud session (Claude Code on the web, a lane with runs_on cloud) draws on the same weekly limit as the Mac. The week % shows it; only the per-lane split misses it, because no session log comes back. Cloud saves the Mac's CPU and RAM, not usage (2026-12-03, the maintainer: "saving macs cpu and ram is still a win"). Cloud only moves where the computer work runs: the usage, the subscription and the rest stay the same, so a cloud item counts like a Mac item with the same model and effort (2026-12-03, the maintainer).

## The maintainer's asks start at once (2026-12-05)

On 2026-12-05 near 01:40 I put a mockup the maintainer asked for off until 07:00, for the day's room the hook prints. The maintainer said the week at 84 % has plenty left, and to start it now.

**How:** an agent the maintainer asks for starts at once while the week has room. The day's room is a guide for the dev chat's own extra work.
