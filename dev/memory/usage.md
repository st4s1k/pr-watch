---
name: usage
description: "Keeping Claude usage down: week only, in %, short sessions, gate read live, API credit used up 2026-11-14, last Fable reset pressed 2026-11-12 17:59 (none left), job-session agent cap, cloud counts, maintainer's asks start at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 556d42d8-fe40-49d0-970e-d9748a1ca0a8
  modified: 2026-11-12T08:30:16.285Z
---

## Usage

Conservative. Pacing gate = a devboard mode, state `~/.pr-watch-dev/state/gate.json` (`mode`, `keep`, `keep_day`); read it, never a number from memory (2026-10-09). Gate holds a build? → `prw-dev run usage --gate` ([[talking-to-the-maintainer]]). Leave it as the maintainer set it.
- Numbers in %, never bare "points" (2026-10-05). Week only: no 5-hour limit since 2026-11-01; `prw-dev run progress` prints only the week.
- Maintainer's reserve = share of the week per work day left, set on the board ("kept for your own work"), not a cron of mine.
- Antigravity sessions never count in the Claude week (2026-10-30).
- New session every 2-3 queue items; topic files carry state; `autoContinueAtUsageLimit` on.
- Shipped build's cost: `prw-dev run buildcost <stamp>`. `get-usage` skill reads the account.
- Usage chart flatlines (Antigravity work, long test runs) → lower "Ahead at most" (`prw-dev run gate-set '{"points":N}'`); asked 2026-11-24, went 14 → 10. Buffer: never below current lead + 1 %, so 1 build fits (maintainer 2026-11-24).
- Cloud session (Claude Code on the web, lane w/ runs_on cloud) draws the same weekly limit; week % shows it, only the per-lane split misses it (no session log comes back). Cloud saves Mac CPU/RAM, not usage (2026-12-03 "saving macs cpu and ram is still a win"): same model + effort = same cost as a Mac item.
Why: 2026-09-28 "more conservative on token usage": 50 % of a week from workflow subagents, 83 % from sessions open 8+ h. Maintainer pays the plan.

## Job sessions count too (2026-11-18)

01:50-02:24 job session API-5673-orders used 4.4 % of the week w/ an agent fan-out, nothing paced it; on maintainer's word I asked it to run ≤ 2 agents at a time, Sonnet; it agreed. Why: 02:31 "keep an eye on API-5673-orders it has a lot of agents running", "maybe help it not get too crazy". How: week jumps ≥ 2 % in 30 min → find the session (ListAgents), ask it to cap agents; job comes first, never stop its work.

## Maintainer's asks start at once (2026-12-05)

~01:40 I put a mockup they asked for off until 07:00 for the day's room the hook prints; they said week at 84 % has plenty left, start now. How: an agent the maintainer asks for starts at once while the week has room; day's room guides only the dev chat's own extra work.

## API credit for the runners

$200 = Ultra plan's monthly API credit (invoice 22 Oct, expires 2026-11-25 UTC). Pays runners while each runner's API credit switch is on (DECISIONS "Each runner picks one source"); runs out → fall back to subscription by themselves. Credit builds don't count in the week. Used up 2026-11-14 ~18:17 (flow watch: "API credit used up: back on the subscription"); runners' builds count in the week again.
Why: 2026-10-24 "Now, until spent": week 98.3 % + credit expiring.
How: balance = Console billing page only. This Mac's `~/.pr-watch-dev/state/api-credit.json` misses spend (said $137 spent when Console showed used up, 2026-11-01). Never state a balance not read this turn.

## Fable resets (history; none left)

- Fable 5.2 may use ≤ 50 % of the week; own bar on claude.ai usage page (read 2026-11-10 17:39 from picture: week 38 %, Fable 27 % of its cap). A reset "refills your Fable allowance and gives back what Fable used on your weekly limit. It doesn't reset your whole week."
- 2026-11-11 21:29 page: "Limit resets, 2 available", "All expire Mar 9, 2027, 9:59 AM GMT+2" (counted 3 on 2026-11-10). 1st used 2026-11-11 ~10:36 at Fable 100 % ("reached 100% fable, used one reset"). 2nd pressed same day ~21:14 ("I've reset fable limits again"), page still showed 2 → my count off by 1 or that press cost none. It refilled the whole week: 21:27 "2 % of the week (resets Mon 16 07:00) ... since the refill of Wed 21:16"; maintainer 21:27 "it just reset the whole week, even though it was supposed to reset only fable usage"; page "Fresh week. 2% of your weekly limit used", Fable 4 %, both reset Mon 7:00. Why whole week: unknown. Mixed use then: ≥ 10-20 % Opus (maintainer 2026-11-12 10:30 "yesterday I had mixed usage I'm sure, there where at least 10+ maybe 20+ percent opus").
- 2026-11-12 ~10:02 pressed at Fable 92 % ("I've reset fable at 92% fable usage"); picture: All models 4 % (resets Mon 06:59), Fable 0 % (Mon 07:00), 1 "Fable reset" card "Expires Mar 9", "Not available right now. Try again in a minute."; no count shown (by 2nd read 1 should be left, not read). Not a whole-week reset (maintainer 10:29 "I don't think it was a total reset, cause I've set fable everywhere, and when I reset weekly usage wasn't at 0% it was few precent"): week was nearly all Fable → fell to the 4 % of other models.
- 2026-11-12 17:20 "last fable reset left" (week 51 %, Fable 92 %, "At this pace you'll run out Sunday night, before Monday's reset"); "after that reset we go back to normal, not everything fable 5.2". I read "normal" = Fable for hard work only; runners back on models of before 2026-11-10. Worker tabs fable-worker-1..5 go away w/ that reset (17:27 "and also fable workers will be gone after reset"); I read: Agent tool + `.claude/agents/` files ([[machine-and-tools]], [[dev-chat-role]]).
- Last reset pressed 2026-11-12 ~17:59 at Fable 99 % ("fable is at 99% resetting"). None left. Fable only plans/orchestrates/decides (2026-11-16, [[fable-role]]); worker tabs gone; delegation by Agent tool. Page after press: not read.
- How: count on no reset; suggest pressing one only in a week near 100 % where Fable used a big share, never at 100 % spent on other models. Once pressed, offer the switch back in 1 line; send no brief to a worker tab before ListAgents. Devboard Settings table = maintainer's.
- This chat runs on Fable 5.2 medium since 2026-11-10 16:16 (maintainer switched it, counting on the 3 resets).

## Runners on Fable (2026-11-11)

Read 2026-11-11 01:46 from the maintainer's devboard picture: every runner + job (Features, Bugs, Tests, Tools, Refactor, Groom, Docs sweep, Doctors, Errors triage) plans + builds on Fable 5.2, source Subscription; Antigravity out of quota until Fri 13 Nov 18:41 → runners drew the Fable bar day + night; "runners stay as set" no longer held. Read the devboard Settings table before saying what runners cost; `~/.pr-watch-dev/state/sessions.json` showed source "antigravity" at the same time = not the live source. Mistake: 01:45 told the maintainer the night uses little Fable from sessions.json + this note, w/o the table.
- Non-Fable use w/ Fable everywhere (2026-11-12): each M/L/XL build spawns 1 review subagent on Opus high (rule 2026-10-15, `dev/runner/prompt.md:47`, `prompt-tools.md:49`), not in the table. `queue-add`'s overlap session runs Sonnet low (read 2026-11-12 11:31). Maintainer saw the Opus review in a build log 11:33: "so this where non-fable usage comes from".
- Back off Fable (2026-11-12 18:05, "change devboard settings after fable reset"): `~/.pr-watch-dev/state/sessions.json` back to models of 2026-11-08/09 from queue.log: every lane plans Opus, builds Sonnet; groom, docs sweep, errors triage Opus; efforts + sources unchanged; a build in flight keeps its model.
