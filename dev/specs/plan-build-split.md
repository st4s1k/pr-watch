# Each runner plans on Opus and builds on Sonnet

The maintainer, 2026-10-15, after asking "how about opusplan for tests?" and "and tools": "I want you to optimize cause
those lower models can be good with a good plan, and faster and cheaper", then "yes queue what you wrote higher" (the
proposal below), then "choose apropriate efforts plz".

Why not opusplan itself: tested 2026-10-15, a headless `claude -p --permission-mode auto --model opusplan` session ran
only on Sonnet 5.5. opusplan uses Opus only in plan mode, and the runners' sessions never enter it. So the split is
the runner's: two sessions per item.

## What you see

- The RUNNERS card's SETTINGS card: each runner (runner, bug runner, tools runner) has two lines instead of one:
  `plan   model: Opus 5.5 ▾  effort: by size ▾` and `build  model: Sonnet 5.5 ▾  effort: by size ▾  [ workflows off ]`.
  The model and effort lists hold "By size". Every other value stays.
- Each item's row in In flight says its stage: "planning", then "building". Watch's header names the stage, its model
  and effort ("plan · Opus 5.5 · high").
- queue.log: one line per session as today, the stage in it (`plan session: READY … · opus · high`).

## What happens by itself

1. **Plan.** Before each build, the runner starts a plan session (label `plan`, the lane's plan settings): Opus, high
   (medium for an S item, whose queue text already names its files and tests). Its prompt is `runner/prompt-plan.md`.
   It writes the plan to `state/plans/<id>-<slug>.md` (tools: `state/plans/tools-<slug>.md`; removed when its item ships or is parked) and ends
   `READY <path>`, `WAITING <title> · <why>` (a decision only the maintainer can make, as the build's step 8), or
   `FAILED <title> · <why>`. It edits nothing in the repo and commits nothing.
   An item built in parts is planned once (2026-11-26, `loops/planfit.rs`). Part 1 writes one section per part,
   headed `## Part <N> (<size>): <title>`, after the notes every part shares. The size is that part's own and only the devboard's Parts list shows it: every step uses the item's size (2026-12-01). Beside the plan, `<slug>.base` keeps the commit,
   the item's part list and the plan session. A later build, after a session that stopped early, reuses the plan. A build gets the whole plan and builds every part not yet built, in one session (2026-12-01). It plans again in the same file when its section is missing or the part list changed. It plans again too
   when the commit is gone or another item changed a file the plan names. From the built commit until its reviews end, the runner
   keeps it in `<slug>.kept` beside the plan. After a stopped or cut-off fix, or a runner that died, the next start
   cherry-picks the commits that start made (one per part), fixes the finds left and runs the reviews left. It does not plan or build the parts again.
2. **Build.** The build session (label `build`, the lane's build settings): Sonnet, high (medium for an S item). Its
   prompt is today's, plus the PLAN NOTE and the plan's text. It builds the plan, test first, and reads only what the
   plan names.
3. **A wrong plan goes back once.** A build that finds the plan wrong (a file or function not there, a test that cannot
   fail first, the change breaking another test) ends `FAILED <title> · plan wrong: <why>`. The runner starts one more
   plan session with that line added ("The build found your plan wrong: <why>. Correct the plan."), then one more
   build. A second "plan wrong" goes on as below.
4. **One retry on Opus.** A build or fix that fails (feature and bug runner: FAILED or no result line, which stops the
   runner today; tools runner: PARKED or no result line, which parks today; the ship's and the tools landing's fix that
   still fails, which parks today) gets one more session on Opus, high, fresh (tools: a fresh worktree). Only then does
   today's path run (stop, park). No retry when the lane's build model is already Opus.
5. **The runner reviews (2026-11-13).** Step 4 of `runner/prompt.md` and `runner/prompt-tools.md` says the review is none
   there. After a READY M, L or XL build the runner starts a review session itself (`loops/plan.rs`, `runner/prompt-review.md`)
   on the Review row of By size (Opus medium for M, Opus high for L, Fable high for XL till set; never Sonnet or Haiku). Its finds go to the build
   session as one fix, two rounds at most. The second round checks only that fix and runs one size down, never below M (XL with the L row, L and M with the M row; 2026-12-01). queue.log counts them. S items still skip the review.
6. **Which stage each session is.** Plan settings: plan, doctor, triage, groom, and the one retry (always Opus high
   unless the plan line says otherwise). Build settings: build, fix, rebase, docs sweep.

## Defaults (each changeable on the board)

| Stage | Model | Effort |
|---|---|---|
| plan | by size: S sonnet, M and L opus, XL fable | by size: S and M medium, L and XL high |
| build | by size: S, M and L sonnet, XL opus | by size: S low, M medium, L and XL high |
| review (M and larger) | by size: M and L opus, XL fable | by size: M medium, L and XL high |
| retry after a failed build or fix | opus | high |

No xhigh or max by default: xhigh is for long unattended runs, and max costs several times high for little gain.

A first version may skip the plan session for S items (their queue text already names their files and tests): an S
item then builds on the build line at medium, and the plan prompt and the "plan wrong" loop apply to M and larger only.

Queued pinned first in the tools queue: the maintainer paused every other runner, "pause all runners except
optimizations, I want to start conserving tokens as soon as possible".

## What stays

S items skip the review. Shipping, the tests job, the usage gate, Pause, STOP, the doctors' limits. Workflows on a lane
still run step 4's review as one workflow (its agents on Opus when the workflow API takes a model per agent).

## sessions.json

New shape, per lane: `{"plan": {"model", "effort"}, "build": {"model", "effort"}, "workflows": bool}`.
Effort values: default, by-size, low, medium, high, xhigh, max ("by-size" stored, "by size" shown).
Runner defaults fill only what a file does not say. Each lists plan model, plan effort, build model, build effort.

- Features, Bugs and Refactor. All four are "by-size".
- Tests. sonnet, medium, sonnet, by-size.
- Tools. by-size, by-size, sonnet, by-size.

An old one-model lane (`{"model", "effort", "workflows"}`) reads as the default plan. Its build takes the lane's model
at the default effort, or the default model when it said "default". Workflows are kept. The board writes the new shape at
its next save. A bad or missing value is its stage's default.

`prw-dev run settings <lane> --stage plan|build --size S|M|L|XL [--says-default]` prints `<model> <effort> <workflows>`.
A model or effort of "by-size" comes from `bySize`'s cell for the stage and size. The table under "Defaults" holds
till set. An old flat bySize is the Plan row. With no size said, M's cell counts.

## Cost and the check after a week

A build's cost counts its plan session (and a second plan or a retry): `usage/buildcost.py` and the board's
`reader/buildcosts.ts` add the sessions named in the build's `.how` (a fourth line: the plan's answer file; a fifth:
a retry's). One week after it ships, compare against the week before: cost per item (buildcost.py), time per item,
parks, and items stopped. Report to the maintainer in %.

## Built

2026-10-15, by the tools runner (Sonnet 5.5).

- `runner/settings.py`: the per-lane shape `{plan, build, workflows}`, "by-size" in the efforts, an old one-model lane
  read as above; `--stage` and `--size`. Tests: `devboard/tests/test_settings.py`.
- `board-window/src/session/mod.rs` (it was `runner/ts/session.ts`): `settings(stage, size)`, the stage by label, `opts.retry` (Opus, high), the stage first in
  the `.how`, the plan sessions and failed builds on its fourth and fifth lines, the model back in the end. Tests:
  `board-window/tests/session.rs`.
- `board-window/src/loops/plan.rs` (it was `runner/ts/plan.ts`) holds `PlanBuild::run`. Both loops use it (`build.rs`, `tools.rs`).
  It runs the plan session (M and larger), the PLAN NOTE, "plan wrong" once and the retry on Opus. The prompt is
  `runner/prompt-plan.md` and the plan files are in `state/plans/`. Tests: `board-window/tests/toolsloop.rs`, `board-window/tests/buildloop.rs`.
- The ship (`board-window/src/ship/shipping.rs`) and the tools landing (`board-window/src/toolsland/`): a fix that does not finish, or leaves the check failing, gets one more on Opus. Tests:
  `board-window/tests/ship.rs`, `board-window/tests/toolsland.rs`.
- `prompt.md` and `prompt-tools.md` step 4: the review subagent's call carries `model: "opus"` and `effort: "high"`.
- The board: `settings.ts`, `reader/sessionsettings.ts`, `components/SessionSettings.tsx` (a block a runner, two lines),
  `components/Watch.tsx` (the stage first in the `.how`), `reader/sessionlane.ts` (a plan
  session is its runner's), `reader/buildcosts.ts` and `usage/buildcost.py` (a build's cost adds its plan and failed
  builds). Version 1.49.0.
- Left as the spec allows: an S item has no plan session; the feature and bug runners' In flight rows show no stage of
  their own (their Watch header and queue.log say `plan session`, then `build session`); the retry always runs on
  Opus, high, with workflows off.
- After a week shipped: cost per item, time per item, parks and stops against the week before, told to the maintainer
  in %.
