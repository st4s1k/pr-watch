---
name: usage
description: "Keeping Claude usage down: week only, in %, short sessions, gate read live, count on no Fable reset, job-session agent cap, cloud counts, maintainer's asks start at once; plans, credits, resets are private"
metadata:
  node_type: memory
  type: feedback
---

## Usage

Conservative. Pacing gate = a devboard mode, state `~/.pr-watch-dev/state/gate.json` (`mode`, `keep`, `keep_day`); read it, never a number from memory (2026-10-09). Gate holds a build? → `prw-dev run usage --gate` ([[talking-to-the-maintainer]]). Leave it as the maintainer set it.
Plans, credits, limits + resets w/ their dates: `~/.pr-watch-dev/private/plans.md`.
- Numbers in %, never bare "points" (2026-10-05). Week only: no 5-hour limit since 2026-11-01; `prw-dev run progress` prints only the week.
- Maintainer's reserve = share of the week per work day left, set on the board ("kept for your own work"), not a cron of mine.
- Antigravity sessions never count in the Claude week (2026-10-30).
- New session every 2-3 queue items; topic files carry state; `autoContinueAtUsageLimit` on.
- Shipped build's cost: `prw-dev run buildcost <stamp>`. `get-usage` skill reads the account.
- Usage chart flatlines (Antigravity work, long test runs) → lower "Ahead at most" (`prw-dev run gate-set '{"points":N}'`); asked 2026-11-24, went 14 → 10. Buffer: never below current lead + 1 %, so 1 build fits (2026-11-24).
- Cloud session (Claude Code on the web, lane w/ runs_on cloud) draws the same weekly limit; week % shows it, only the per-lane split misses it (no session log comes back). Cloud saves Mac CPU/RAM, not usage, and that alone is worth it (2026-12-03): same model + effort = same cost as a Mac item.
Why: 2026-09-28 the maintainer asked to spend fewer tokens: 50 % of a week from workflow subagents, 83 % from sessions open 8+ h.

## The dev chat's room is a guide, not a gate (2026-12-19)

At 02:3x I told the maintainer "when the room runs out, no new agent starts"; they corrected me: no gate holds the dev chat, its pace is my call. How: the hook's room line + the even week line = my own pacing guide; pick the pace myself (more when the work is worth it), say it in 1 line w/ why; never say a gate stops me. Mac load rules (<= 3 hand builds compiling) are separate and stay.

## Job sessions count too (2026-11-18)

A job session used 4.4 % of the week in 34 min w/ an agent fan-out, nothing paced it; on maintainer's word I asked it to run ≤ 2 agents at a time, Sonnet; it agreed. Why: job sessions w/ many agents are to be watched + helped to stay small. How: week jumps ≥ 2 % in 30 min → find the session (ListAgents), ask it to cap agents; job comes first, never stop its work.

## Maintainer's asks start at once (2026-12-05)

I put a mockup they asked for off by hours for the day's room the hook prints, though the week had room. How: an agent the maintainer asks for starts at once while the week has room; day's room guides only the dev chat's own extra work.

## API credit for the runners

Pays runners while each runner's API credit switch is on (DECISIONS "Each runner and job runs on Order or one source"); runs out → fall back to subscription by themselves (flow watch: "API credit used up: back on the subscription"). Credit builds don't count in the week, builds w/o it do; is there credit now: private plans.md.
Why: 2026-10-24 spend it first until gone: week nearly used + the credit expires.
How: balance = Console billing page only. This Mac's `~/.pr-watch-dev/state/api-credit.json` misses spend (2026-11-01). Never state a balance not read this turn.

## Fable

- Fable has its own cap inside the week, w/ its own bar on the claude.ai usage page. Count on no reset. One is there again → suggest pressing it only in a week near 100 % where Fable used a big share, never at 100 % spent on other models. Once pressed, offer the switch back in 1 line.
- Not everything on Fable (2026-11-12): it plans/orchestrates/decides + researches for its own plan, never builds (2026-11-16, 12-19, [[fable-role]]); delegation by Agent tool ([[machine-and-tools]], [[dev-chat-role]]).
- Devboard Settings table = maintainer's. Read it before saying what runners cost; `~/.pr-watch-dev/state/sessions.json` may name a source that isn't the live one (2026-11-11 I said runners use little Fable from sessions.json + this note, while the table had every runner + job on Fable).
- Non-Fable use w/ Fable everywhere (2026-11-12): each M/L/XL build spawned 1 review subagent on Opus high (rule 2026-10-15), then in no table; sessions.json has a review row per size now. `queue-add`'s overlap session runs Sonnet low.
- Backing off Fable (done so 2026-11-12): sessions.json goes back to the earlier models, read from queue.log (then every lane plans Opus, builds Sonnet; groom, docs sweep, errors triage Opus); efforts + sources unchanged; a build in flight keeps its model.
- This chat runs on Fable 5.2 medium since 2026-11-10 (maintainer switched it).
