---
name: the-usage-gate-has-three-modes-whole-workdays-and
date: 2026-11-30
section: how-we-build
state: in force
---

# The usage gate has three modes, one per control: `whole`, `workdays` and `calendar` (2026-11-30).

The dev tools' gate keeps three modes. `whole` sets no limit. `workdays` keeps a reserve for job work that falls
through the week: 60 % on Monday, 92 % on Friday, 100 % from Friday's end. `calendar` paces the week like a token
bucket, and `points` is the bucket's size. `share` folds into `workdays` with `keep_day` as saved. `line`, `budget`,
`rate`, `auto` and `auto-daily` become `calendar` with `points` as saved, and their own numbers are no longer read.
`Gate::read` maps the old words once, in the place that already maps a file with no mode. The app gets no mode
picker. It keeps its four limits in Settings › Usage, and its Usage window already has the chart, so the item
`app-usage-pane` is deleted. This retires "Their own rate is one line for the week" (2026-11-10).
Why: the dig on 2026-11-30 (`~/.pr-watch-dev/topics/usage-modes.md`) found nine modes for three controls. Last week
used only `calendar`, `share` and `whole`, and `share` was cut by hand from 20 to 8 as the week went on. The
maintainer, 2026-11-28: "I think we have too many modes". The maintainer said "ok" on 2026-11-30 to
[usage-modes-1], [usage-modes-2] and [usage-modes-3].

Changed 2026-12-02: `workdays` keeps a measured reserve, not fixed day steps. The gate reads what PR Watch and the
maintainer's own sessions (the dev chat too) used per day this week. It keeps that rate times the days left to the
reset. Builds get the rest. Why: a fixed keep of 42 took each busy day of job work out of the tools lane's share.
The maintainer, 2026-12-02: "adjust the limit for the PR Watch and My Sessions (like this one) usage dynamically",
then "ok" to the measured reserve.

Changed 2026-12-04: `calendar` has a toggle, "Follow the week's line". On, builds stop at the week's line, and
`points` is not read. The line is set each day at 07:00, from the week used to 100 % at the reset. Why: the
maintainer asked for a toggle in calendar mode on 2026-12-04 ("I just want a toggle").

Changed 2026-12-09: the three modes pace every weekly subscription source, each by its own week. These are the Claude week, the Antigravity Claude pool and the Antigravity Gemini pool. One mode and one set of numbers hold for all three. At a pool's line a session takes the next source in the list, as at the Claude week's line. A gate wait never moves onto a paid API source. On an Antigravity pool, `workdays` keeps `keep_day` % for each workday left, because agy cannot tell builds from your own sessions. The modes read the 7-day week only. A pool at 0 % of its 5 hours still rests until its refill. Paid API sources stay unpaced. Why: the Antigravity Claude pool ran dry midweek while the modes paced only the Claude week. The dev chat picked one rule for all three over one rule per source while the mode was away. It adds no picker, and the modes stay three (topic pace-every-source).

Changed 2026-12-09 (later): the source in use is the one that runs after its fallbacks. A source that is used up,
off or at its line is not the source anymore, so every place that names a source, a CLI or a model names the one
that runs: the bottom bar, the Usage card, the chat's model picker and the in-flight cards. The bottom bar's second
word says "Sessions: <CLI>", next to "Builds: <source>". Why: the maintainer, 2026-12-09, "if a source has fallen
back on another source it is not the source anymore", and they picked "Sessions: Claude Code" for the bar.

Changed 2026-12-15: a source paused by the usage gate waits for room instead of falling back to the next source, unless a toggle in Sources ("Fall back on usage gate", off by default, with an info circle explaining what it does) is turned on. Fallback on unavailability (source off, missing login/key, exhausted 5 h/100 % quota, or error) still moves to the next source in order. This revises "At a pool's line a session takes the next source in the list, as at the Claude week's line" above. Why: the maintainer, 2026-12-15: "source should not fallback on usage gate limit, only on unavailability of the source, if antigravity reaches the limit, it doesn't mean we should switch to claude, or at least we should consider it a toggle in sources with an info circle explaining what it does, off by default".

Changed 2026-12-15 (later): PR Watch's own Usage pane across every edition gets the same chart and three-mode gate as the devboard. This covers `Week`, `Day`, and `5h`, with `whole`, `workdays`, `calendar`, `follow_line`, `points`, `spend`, `corner`, and `gap`. This replaces the 2026-11-30 line "The app gets no mode picker." Why: the maintainer, 2026-12-15: "also there's no usage control, similar to dev tools, for the app itself, should be in all editions", then "I mean the chart with all the cool stuff foor managing usage".
