---
name: the-hunt-the-app-gets-quicker-and-more-stable-by
date: 2026-12-17
section: how-we-build
state: in force
---

# The hunt: the app gets quicker and more stable by numbers, and that work goes before new features (2026-12-17).

The hunt is a loop. Measure the installed app, and take what costs the user most. Show the fault with a red test or a
number. Fix it. Measure the same number on the installed app the next day. A fix that did not move its number is opened
again. A limit that holds gets tighter, so the gain cannot slip back. Tests that break things on purpose (a kill in the
middle of a write, no network, a full disk, random presses) run on a sandbox copy, never on real data or real PRs.

The limits for the native app:

- CPU with nobody at the app: under 2 % of a core between checks, and at most 4 s of CPU for one check.
- Check round: 19 of 20 rounds end within 20 s.
- Window: no frame longer than 0.1 s.

Bugs, speed and structure go before new features until the limits hold. A feature that is already built still ships.
The hunt may use the Claude usage that the job work leaves free, until the Claude period ends. The usage
gate stays in force.

Why: on 2026-12-17 the maintainer asked for "the quickest and the most stable piece of software", with a stable
structure to follow and a way to verify the progress. They said "ok" to the limits, the order and the usage the same
day ([hunt-1], [hunt-2], [hunt-3]). The limits in "Speed and weight are budgets, measured by tests" are about the old web
page. Measured that night on v1.442.0 and the week before: about 13 % of a core with nobody at the Dev app, 10 to 11 s
of CPU a check, 19 of 20 rounds within 69 s, 247 frames over 0.1 s in a week.

The downside: new features wait, and a limit can need a large change first.

Then (2026-12-17, topic stability-tests-on-a-copy, picked by the dev chat): the tests that break things come in the
order of what really broke in the last 30 days. First come network cuts (12 of 18 errors), then random presses in the
window (about 14 fixes) and sleep (5 fixes). Saves get a root fix: every state file is written by one safe save, and an
update swaps the app in one step. Two things are left out: switches for planted faults inside the shipped code, and a
test on a disk that is really full. In those 30 days no disk was full, and no kill left a broken file. Both come back
when Errors shows one such case.
