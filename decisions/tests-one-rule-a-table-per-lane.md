---
name: tests-one-rule-a-table-per-lane
date: 2026-10-27
section: how-we-build
state: in force
---

# Tests: one rule, a table per lane (2026-10-27).

The builder's copy is BUILDING.md's "Tests" section; the runner pastes
it into the app and bugs build prompts from the base commit (`dev/runner/ts/testrules.ts`). The app and bugs build
prompts hold no other copy.

| Lane | Rule |
| --- | --- |
| app (features) | Fully covered: each behaviour, each "What you'll see" and "Expected" line gets a test, written first and seen failing. A look line gets its component or page test too. |
| bugs and tools | A test that fails without the change, only where a break hurts (pushes, merges, replies, state, a runner, the queue); none for looks. |
| page tests | Parked until maintenance, apart from the feature exception above and the tests queue fixing old ones. |
| tests job | The release runs the full suite on main's head before it tags; a failure goes to the tests queue. The tests job only scans each new release (SonarQube, bundled files). |

Why: the item's own words, the maintainer, 2026-10-27: "no, drop test-later, queue it". The rule sat in eight places, so
the 2026-10-26 "features fully covered" change reached builders by a side note. The `.test-later` switch (builders write
tests and run none) is gone. Builders always run the tests they write.
Then (2026-11-10): no test for words, markup or CSS, and a page test only where a control is pressed. The runner
refuses a browser test in a bug or tools commit. The 35 page tests that press nothing go, with the other dead tests
(a 122 s wait, duplicate parity tests, two timing tests). Why: on 2026-11-09 tests ran 588 of 1,020 minutes from
07:00 to 24:00 and caught 2 real failures in 60 runs. The maintainer picked "No page test" at 00:33 (topic
too-many-tests).
