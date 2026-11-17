---
name: a-flaky-test-is-a-bug-queued-the-same-day-then
date: 2026-10-04
section: how-we-build
state: in force
---

# A flaky test is a bug: queued the same day, then fixed or deleted.

A test that fails in the full run and passes 3
of 3 alone does not block the release. The runner ships and names it in flaky.log. It becomes an S · bug queue item at
once. A test flaky a second time is rewritten or deleted, never retried around.
Why: the same "ok" (Martin Fowler, "Eradicating Non-Determinism in Tests"). The last five full runs on 2026-10-04
failed, mostly on tests that passed alone, and the same tests kept failing. From 2026-10-05 until "Tests never write a
file a running app reads in place" and "The test suite sets up once per class" are both on main, a new flaky test is
only named in flaky.log and not queued. The runner's queue-add.py parks it. After that, it is queued as before. Fixed
by family, not one test at a time. A clock file, the fake gh's flaky.json and its fixtures are written only through
tests/sandbox.py (`set_clock()`, `box.flaky()`, `box.change_fixture()`). They are written whole, under the fake gh's
lock where it reads them. A guard (tests/inplace.py, in test_architecture) names any other write of them, file and
line.
Why: the maintainer (2026-10-05): "are the flaky tests actually fixed or do they always spawn new bugs that starve the
queue? ... if it is a perpetual loop of spawning bugs, what's the point", then "yes do all three". Three of that day's
fixes had one cause, a file rewritten in place while the app's loop read it.
