# The full suite runs in under 15 min at 4 jobs

The maintainer (2026-10-06): "man tests take long...", then "yeah but 44 min for the full suite? even our services
run under 15 min". DECISIONS already sets the goal ("10 min at 4 jobs"); this item gets under 15 and holds it.

## Measured (full run of 63f8e43, 2026-10-05, 1,162 tests, 10,943 s of work over 4 jobs = 46 min)

| Class | Tests | Work | Per test |
|---|---|---|---|
| test_pages.Pages | 136 | 2,073 s | 15 s |
| test_sessions.Background | 74 | 1,951 s | 26 s |
| test_sessions.PrivateReview | 32 | 976 s | 31 s |
| test_update.AutoUpdate | 31 | 659 s | 21 s |
| test_server.Changes | 24 | 524 s | 22 s |

Those five are 56 % of the time. One Background test alone, normal priority: 6.3 s (setup and test); at the runner's
old utility priority: 9.1 s; in the full run: 26 s. The runner's utility clamp is gone (tools, 2026-10-06).
Setups: 446 parts of at most 3 tests each (tests/parallel.py PART = 3), each with its own sandbox (49 installs, 86
copies, 311 dashboard starts, 58 Chrome starts).

## What

1. Measure first, on this Mac at normal priority, 4 jobs: the full run's time and each class's share, into the item's
   report.
2. Fewer setups: a larger PART where a class's setup is the cost (try 6; keep each part's wall time balanced so no
   class sets the run's end).
3. The five classes above: find where each test's seconds go (setup, process starts of the fake gh and the scripts,
   waits for a loop's next turn), then cut it: share a set-up sandbox across a class where the tests do not change
   it, drive the watcher's and the review's loops by the injectable clock instead of waiting for their turn, and move
   checks of words and decisions down to plain functions (DECISIONS "Words and logic are tested as plain
   functions"). Every assertion stays, or moves with its check.
4. Hold it: tests/budget.py prints the full run's minutes next to the counts; the ratchet in tests/architecture.json
   keeps the counts going down (DECISIONS "The suite has a budget").

Done when a full run at 4 jobs takes under 15 min on this Mac, three times in a row.
