---
name: the-queue-runner-builds-the-queue-one-fresh
date: 2026-10-04
section: how-we-build
state: in force
---

# The queue runner builds the queue, one fresh session per item

(`dev/run-queue.sh`, in tmux). A session builds and
commits. The script checks that its scripts parse, pushes and releases. A tests job beside it runs the full suite (4
jobs) on each release, without tokens. The next item builds while the one before is tested. A lost network waits and
retries. Every session and helper runs on Opus. A usage gate pauses builds while the week's use runs
15 % ahead of the calendar. Other Claude sessions' edits to the installed skills are brought into the
repo first, made neutral.
Why: the maintainer wanted queued work finished while away with conservative token usage. They also wanted no Sonnet builds because they did not trust it yet, and edits from other sessions preserved.
Four jobs run instead of six since 2026-10-04 with the maintainer's approval. At six jobs, load reached 70 and Chrome timed out.
Then (2026-10-27): running every session on Opus and the fixed 15 % gate are retired. Models and efforts come from the model tree (`dev/specs/model-effort-tree.md`). The gate is a mode with its points in `dev/state/gate.json`.
Also (2026-10-07): the tools have their own queue and runner; finished items go live at once, not when a batch ends. The maintainer asked for a dedicated queue card with In flight below, automated runs, and clear visibility into progress.
Then (2026-11-10): the runs that were Opus at max or xhigh run on Fable 5.2 at high. Those are XL and L plans and
max-effort digs. Builds stay on Sonnet, and the groom and reviews stay on Opus. First the runner, the
Antigravity runner and the meter learn Fable. They read its limit line, keep it from turning into Sonnet,
and count its price. Why: Anthropic puts Fable at high level with Opus at max for about half the cost.
Nothing picked Fable, and an XL plan at Opus max cost 2.10 M units. The maintainer picked Fable at high
at 02:00, over xhigh, as a sure saving rather than a gain no test can show.
Then (2026-11-10 02:25). An M, L or XL item's review is a runner step between build and merge. It is not a
line in the build prompt, and it cannot be skipped. Its model and effort are a Settings row, by size. M reviews on
Opus at high, L and XL on Fable 5.2 at high. The queue log counts what each review finds.
Why: the prompt line ran in 8 of 99 such builds since 2026-10-28, as Sonnet skipped it "to save cost".
It found 3 real problems in 8 runs. The maintainer picked all of it at 02:24, for quality, not saving.
Then (2026-11-12 12:25). The Review row by size of 2026-11-10 stays. M reviews on Opus at high, L and XL on Fable
5.2 at high. Two things join it. The In flight card's "Runs on" row names the review's model and effort, and an S
item names none. The fixed `model: "opus"` and `effort: "high"` lines leave the runner's three prompts. The floor is
the rule of 2026-10-15 only. A review never runs on Sonnet or Haiku. There is no floor "never below the build's
model". Why: the fixed line put an Opus review under every Fable build, and the devboard did not show it. A Review
cell per runner was picked first and queued at 11:38. Its picture (~/.pr-watch-dev/mockups/runner-review-model/sheet.png) showed
three faults. All five runners build on Fable, and on a Fable build the cell's model list had one live row. The cell
did not fit the narrow view, where it needed 653 pt and the card has 576. One cell per runner cannot split by size, so
M could not get a cheaper review than L and XL. The row by size fits the narrow view and keeps that
split. At 11:35 the maintainer approved the cell, then at 12:25 took our picks for the row after seeing the mockup. Tools item review-step builds it. The queued runner-review-model went, with its cell.
Then (2026-11-12, the dev chat, the maintainer remote): in auto (daily) an overrun is spread over the rest of the
week. A look that finds the builds over their line starts the line again at their use. Its slope is the room left
over the time to the reset. Was: the gate held every build until the old line caught up, 14 hours on 2026-11-10.
Why: a switch of mode, a VIP build and a build over its estimate all leave the same debt. One rule in the pieces
covers the three with no new number. The gap between two builds stays one build's cost at the slope, about 2.4 h
for 0.4 %. A smoother pace would borrow from the later days, which auto (daily) exists to prevent. Tools item
overrun-spread. The maintainer may undo it with a word.
Then (2026-11-12 23:58, the maintainer): rate mode gets a toggle, from Monday or from now. From now, the builds'
line starts at their use when the rate is set and climbs by the rate to the reset. A new rate starts a new piece.
From Monday stays as it was. Why: on Thursday night "starts at" said nothing useful, and the maintainer asked for a
line from now at a chosen angle. At 23:32 the gate went from auto (daily) to rate on the maintainer's word, until
auto (daily) is fixed (topic daily-pace-front). Tools item rate-from-now.
Then (2026-11-13 01:32, the maintainer): auto (daily) sets the builds' pace from now on every look. The pace is 100
less the week's use less the share kept for the maintainer to the reset. It is spread over the time
left and smoothed over a few hours. The kept share counts Saturday and Sunday too, learned like the
work day. A first piece takes its slope from the look, never from the day's start.
Was: the kept share counted work days only, and a piece kept the slope of the day's start. So builds
got 15.3 % a day on Thursday night, while the week stood 37 % under the calendar. Why: at 00:03 the maintainer asked for an adaptive pace that smooths out and slows down to last until the week reset. At 01:32 they approved `[daily-pace-front-1]`. The gate runs on rate, 20 % a day, by hand since 01:33 until this lands. It folds into the tools item overrun-spread, first in tools.
Then (2026-12-22, dev chat pick): the review's model and effort are what the By size row in Settings shows; till set
they are the defaults in the dev board's code (M and L on Opus, XL on Fable). The numbers above are history. Why: since
2026-11-26 a session runs on what Settings shows, and the text named other numbers than the code.
