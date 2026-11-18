---
name: the-tests-jobs-failures-have-their-own-queue-and
date: 2026-10-21
section: how-we-build
state: in force
---

# The tests job's failures have their own queue and runner.

Each test that fails in a release and again in its
rerun, and each flaky test, is queued in `dev/tests-work.md` (`queue-add.py --lane tests`, `inbox/tests/`). It does
not go in the Bugs. A fourth runner, the tests runner (tmux pr-watch-testfix, LANE=testfix), works it with the bug
runner's loop, in its own folders. The items stay "S · bug". Four builds run at once (feature, bug,
tests, tools) and one full suite. The tests runner runs the failing test's file at most, never the full
suite. It starts an item only while the load average is under its limit (setting `testfix.load`, default
20). The items already in the Bugs move once (`runner/tests-move.py`).
Why: the maintainer (2026-10-21): "I basically want to take the tests from the bug runner queue and put them in a
separate runner to run in parallel, and not pile up" (47 failing-test items sat among the bugs), yes to the mockup of
the Tests lane (~/.pr-watch-dev/mockups/tests-lane/).
