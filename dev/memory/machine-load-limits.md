---
name: machine-load-limits
description: "Keep the maintainer's Mac cool: one full test suite at a time (the tests job), TEST_JOBS=4; four builds at once since 2026-10-21 (feature, bug, tests and tools runner; builders run no tests, the tests runner one test file at most)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 21bee1ae-0c72-4649-8d6e-f8f12cadcf70
  modified: 2026-10-04T11:59:19.964Z
---

Run at most one full `tests/run.sh` at a time (since 2026-10-06 that is the runner's tests job). Builds: the feature runner and the bug runner build side by side since 2026-10-06 (the maintainer picked a second runner; builders run no tests while `.test-later` exists, so a build is light). Since 2026-10-07 a third: the tools runner (the maintainer picked "tool runner" for work.md; its checks are devboard/check.sh, about 20 s, no full suite). Since 2026-10-21 a fourth, the tests runner (the maintainer's word: yes to a separate runner for the tests job's failing tests, "to run in parallel, and not pile up"): it runs one test file at most (`TEST_JOBS=4 nice -n 10 tests/run.sh <module>`), never the full suite, and starts each item at once whatever the load (the maintainer, 2026-10-22: the load guard held it idle; deleted). No fifth build. Full suites run with `TEST_JOBS=4` in the queue runner (run-queue.sh suite() and the doctor prompt); builders' module runs stay at `TEST_JOBS=4`; never the CPU-minus-one default of 9. Tell build/merge agents the same.

**Why:** on 2026-09-26, four parallel builds plus two merge agents each running the full suite (9 jobs, each spawning many Python fake-gh processes and Chrome) pushed the load average to ~290 on 10 cores; the maintainer asked why the MacBook's fan was running. On 2026-09-29 the maintainer chose 6 ("faster suite"). On 2026-10-04 the suite alone at 6 jobs ran at load 50–70: test_pages parts took 16 min, Chrome timed out, every full run failed and needed a 30-min rerun; the night of 2026-10-03/04 shipped nothing. The maintainer said "yes" to dropping it to 4. DECISIONS.md says 4 since afcf186.

Since 2026-10-03 the runner runs at `nice -n 10` (since 2026-10-06 without the utility QoS clamp, which held the tests to the 2 efficiency cores) (run-queue.sh start): a suite at full load made the installed dashboard's 20 s GitHub read take 5 min, and its page sat blurred under "Reading GitHub…" ("I get this often").

Ticket sessions go first (2026-10-21, the maintainer: "ticket flow never waits on the dev pipeline"): the dev runners hold, and the tests job stops its suite, while a ticket session waits for the Mac (`pr-watch-ctl.sh mac-waits`; README "The queue runner").

**How to apply:** start heavy jobs (suites, builds) with `nice -n 10`; queue items sequentially instead of side by side; check `uptime` before starting another heavy job. Speed matters less than a quiet machine. See [[autonomous-queue-work]].
