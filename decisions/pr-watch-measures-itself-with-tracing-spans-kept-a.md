---
name: pr-watch-measures-itself-with-tracing-spans-kept-a
date: 2026-11-27
section: how-we-build
state: in force
---

# PR Watch measures itself with tracing spans, kept a week; slow parts become bugs through Errors triage (2026-11-27).

PR Watch measures its GitHub and Jira calls, check rounds, sessions, queue steps and window frames with `tracing`
spans. The spans go to a local file, one a day, and 7 are kept. Nothing leaves the Mac. A span over its budget sends
one error report, and the Errors triage job opens the bug, as draw lag does. At the daily rotation, before the day's
spans file moves to the archive, the Refactor finder reads that one file. Its code turns the spans into numbers, and
a speed item needs a number. No model reads raw spans. The finder opens no bugs. No new job is added.

Why: on 2026-11-27 the maintainer asked for a tested library. They wanted every useful part of the window and the
backend tracked, without a cost to speed. They first asked for OpenTelemetry. `tracing` is already in four
crates and is as well tested, so they picked tracing as a great library. OpenTelemetry can be
added later as a layer on the same spans. The maintainer did not want the finder going through the archive, and
asked to align it with the archiving. It runs at the rotation, not at a clock time, because the Mac may sleep through
midnight and the rotation then runs on wake.

The build starts with a plan session that works out the spans, their budgets and the file format first.

Then (2026-12-08, topic dev-tracing, the dev chat from the maintainer's words): the dev tools measure themselves the
same way. Each runner session, cargo check, wait, hook verdict, dev chat reply and agent writes a span. The span holds
its time, its result, its tokens and its cost. The spans use the app's format and writer, one file a day, and 7 are
kept. `prw-dev trace` reads them for the dev chat, and no screen shows them yet. At the same daily rotation the
Refactor finder also reads the dev tools' day file, with code. It queues at most 3 tools items a day, each with its
number. They name the slowest steps, the costliest sessions, the steps that fail again and again and the hooks that
misfire. A tools item from the finder may be a fix, because no Errors triage reads the dev tools. There is still no
new job. Why: on 2026-12-08 the maintainer asked for a trace of each dev tools step with its time, result and tokens.
It helps the dev chat debug and cut waste. They also asked for a regular job that queues tools items from it, and
named the refactoring job. A dig found 879 of the dev chat's 6,611 Bash calls in one week reading logs and transcripts
by hand. The tools item comes from topic dev-tracing.

Then (2026-12-10, topic ship-lock-waits): the Refactor finder uses self-time (subtracting child spans) with per-run and wait budgets instead of blind daily sums. Failures and hook refusals still queue tools items. Slow steps and token spikes open a waiting topic and dig instead. Deduplication checks queued, parked, later, done (7 days), open topics and a 7-day cooldown file. Why: blind sums queued dead-end stubs that parked and re-queued. The maintainer picked this in quiz [ship-lock-1].

Then (2026-12-14): a dedicated `Optimizer` job replaces the trace pass of `Refactor finder`. It runs in tmux `pr-watch-optimizer` once a day after log rotation. It records a 30-day scorecard in `state/perf-scorecard.json` with limits that tighten by 20% after 3 active days below limit. It checks `wait:train` by per-wait p95 at 25 min and tracks each lock span on its own. Failing steps and hook refusals queue bug items in the `tools` lane. For the top bottleneck, an `optimizer` session digs the root cause and auto-queues up to 2 `dev/` fixes a day at high priority. Changes to the app, its UI, or `DECISIONS.md` still open a waiting topic. Each shipped fix checks before and after numbers on the next trace and reopens right away if it stays over limit. Why: on 2026-12-14, the maintainer asked for a dedicated job like groom and refactor finder to drive overall performance and efficiency fixes without manual reminders.

Then (2026-12-22): a window frame over its budget is not reported when the computer was busy and the window's own processor time was within the budget. Its line stays in the span log. Both must hold: a frame that waits on a calm computer is still reported, and so is one that worked longer than the budget on a busy computer. Why: a busy computer had made a fixed alert come back. Decided by the dev chat (2026-12-22).
