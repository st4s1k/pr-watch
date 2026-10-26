---
name: test-later-mode
description: FEATURE builds changed 2026-10-26: every feature ships fully covered by its own tests (a test per behaviour and visible part; no full-suite gate); bug/tools builds ship after a parse check; the tests job stays
metadata:
  node_type: memory
  type: project
  originSessionId: 91641b9c-ea39-475f-9f89-425e92ea9259
  modified: 2026-10-26T14:09:47.604Z
---

Since 2026-10-06 the queue runner (dev/run-queue.sh) releases each item once its changed
scripts parse; a tests job (tmux `pr-watch-tests`) runs the full suite on each new release tag in ../pr-watch-test,
beside the builds, and queues each real failure as an S · bug item ("<test> fails on vX.Y.Z"); its state is in
`tests-job.json` (the devboard shows it). While `.test-later` exists, builders write tests and run none (the
suite-speed item is the exception). Push replays over a release use ../pr-watch-ship, never ../pr-watch-test.

**Why:** the maintainer: "can you write the tests for the features, don't run them, deliver the features, improve
the test performance to be much faster, and then run all the tests?", then "tests can be a separate parallel job on
the release tag or something, and you can add bugfixes to the queue later", "can be displayed on the devboard as
well" (after "man tests take long..." and "44 min for the full suite? even our services run under 15 min").

**How to apply:** expect bug items from the tests job, especially early (tests written but never run); remove
`.test-later` once the suite is fast if builders should run their own tests again (ask the maintainer). Related:
[[usage-conservative]], [[machine-load-limits]].

2026-10-08, asked whether builders should test again now that the suite takes 13 min (it took 44): "keep testing
later".

2026-10-13, "should we use TDD" → "yes, queue both": builders now write each test first and run it alone, red then
green (tools queue item 1); still no full suite or module runs, the tests job keeps those. pr-implement goes
test-first per criterion too (PR Watch queue).
2026-10-13, asked to move the tests job to GitHub: dropped ("forget then"). Actions is off on the personal repo on
github.example.com (0 runs; release-dmg.yml never ran, releases are built and uploaded from this Mac), GHES has no
GitHub-run machines, a github.com copy gives about two Linux runs a day and moves code off the company host, and 24
of 133 test files need a Mac. Don't propose it again unless the host or a company runner changes.
2026-10-13 evening, the maintainer: "yes I want fast development" (and "I thought we go TDD"). Built by hand while
the tools runner was paused: TDD live in the build note (tools ea51ee8: TEST FIRST, single-test runs, move-outs run
their modules); an S item's build skips the review subagent (b73ec0c; the review is a third of a build's cost); the
tests job queues one item per failing test file, M past 3 tests (10d8328); the 22 queued test bugs were merged to 12.
2026-10-26, the maintainer: "need a new rule, that will probably also save us some token rate usage, no feature build goes untested (fully)", "it may be slow to deliver, but this will make the building queue go slow, and probably save us some usage rate", then (correcting my "full suite before ship" reading) "I meant fully covered with tests the feature". So every feature (app lane) build writes a test for each behaviour and visible part its item names, each failing without the change, and ships only when they pass; a ship gate refuses untested changed code. No full-suite gate. Replaces, for features, "tests only where a break hurts" and "the maintainer is the page's test". Bug and tools builds unchanged; the tests job stays as their net (changed files per release, the full suite nightly: testpick.ts). Why: an untested feature breaks later and costs a separate fix session (A2 that day: 61 min, 1.59 M). DECISIONS Then lines and the pinned tools item, 2026-10-26.
