---
name: the-suite-has-a-budget-held-by-counts-not-by-the
date: 2026-10-04
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The suite has a budget, held by counts, not by the clock.

A full run counts its installs, server starts and Chrome
starts; a ratchet in `tests/architecture.json` lets them only go down. Its time goes into queue.log for each run; the
goal is 10 min at 4 jobs. tests/run.sh prints the counts ("== budget", `tests/budget.py`) and after a full run holds
them to `"suite"`. More fails, and fewer says the `--lower` line to commit. A Chrome started again after one stopped
answering is said, not held. So are the waits that gave up (`box.wait_for`, 60 s each). The job's output names each
one's line. So are the ten slowest tests (`tests/slowest.py` times each test of every job). The next cut of the run's
time starts from them.
Why: the same "ok". A limit on the clock fails on a busy Mac, a flake of its own. The counts are the same on any Mac.
On the slowest tests and the waits, a test of test_update waited 60 s for nothing in every run. A stopped child of the
test still counted as running. It was found only by timing its class's tests one by one by hand.

Retired (2026-12-22): the Python suite, with `tests/run.sh`, `tests/budget.py`, `tests/slowest.py` and `tests/architecture.json`. That no test hangs on the clock stands in "A test waits for what it checks, never for a time, and holds on a busy Mac".
