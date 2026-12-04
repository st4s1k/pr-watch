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
