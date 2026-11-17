---
name: shipping-never-waits-for-the-full-suite-builds-run
date: 2026-10-05
section: how-we-build
state: in force
---

# Shipping never waits for the full suite: builds run their changed files' tests; a tests job runs the rest after each release; failures come back as bug items.

Builders write the tests and run those of their changed files (see Tests).
The tests job takes the newest release tag, one run at a time. It reruns failed tests alone, names flakes in flaky.log
and queues each real failure as an S · bug item ("<test> fails on vX.Y.Z").
Was: Shipping never waits for tests. Each item is released once its scripts parse. A tests job runs the full suite on
each release beside the builds, and what fails comes back as a bug item.
Why: the maintainer (2026-10-05/06): "how come we were developing the app so fast at the beginning, 80% done, and now
it's so fricking slow, do we overtest?", "can we build first and test later? I wanna see progress", "can you write the
tests for the features, don't run them, deliver the features, improve the test performance to be much faster, and then
run all the tests?", then "tests can be a separate parallel job on the release tag or something, and you can add
bugfixes to the queue later". The full run grew from 13 min (500 tests) to 44 min (1,160) and set the runner's pace.
The cost, accepted: a release can carry a bug until the tests job's run on it, and its fix item.
Then (2026-10-25) before a build's commit is pushed and released, it runs its changed files' tests (`tests/run.sh
--changed`, leaving out parked page tests). The full suite stays on the tests job after each release. Why: measured
across 130 Tests queue items and 86 builder commits, `tests/run.sh --changed` catches 72 % of all queued test failures
(94 % of the last 50). The median cost is 0 s across all commits and 12 s on code-changing commits (2.9 min average).
The maintainer picked "Run all changed files' tests (`tests/run.sh --changed`) before push".
Then (2026-10-26) no feature build ships without tests. A feature (lane app, the feature runner) ships fully covered
by its own tests. The maintainer: "need a new rule, that will probably also save us some token rate usage, no feature
build goes untested (fully)", then "it may be slow to deliver, but this will make the building queue go slow, and
probably save us some usage rate", then, correcting a first reading (a full-suite run before every feature ship,
dropped): "I meant fully covered with tests the feature". The build writes a test for every behaviour and every
visible part its item names. Each "What you'll see" and "Expected" line has a test that fails without the change. It
runs them, and ships only when they pass. The ship check refuses a feature commit whose changed Python lines in bin/
and dashboard/ no test runs. On 2026-11-07, in the dev chat, with the Python app gone, a test file is a Rust test
(under crates/*/tests/ or dev/board-window/tests/). The Python line measurement is dropped. A changed dashboard/ui/
component must still be named by a changed test. No full-suite gate. Bug and tools builds stay as they are. Why: a
feature without tests breaks later and costs a separate fix session; slower builds are accepted.
Then (2026-10-13): the tests job on GitHub was dropped ("forget then"). Actions is off on the company host (0 runs;
release-dmg.yml never ran, releases are built and uploaded from this Mac). That host has no GitHub-run machines. A
github.com copy gives about two Linux runs a day and moves code off the company host. And 24 of 133 test files need a
Mac. Do not propose it again unless the host or a company runner changes. Also, "should we use TDD" got "yes, queue
both". Builders write each test first and run it alone, red then green. pr-implement goes test-first per criterion.
And (2026-10-08), asked whether builders should test again now that the suite takes 13 min (it took 44): "keep testing
later".
Then (2026-10-27): see Tests.
Then (2026-11-10): the tests job runs once an hour on the newest release, not after every release, and the night run
stays. A break may then sit in a release up to an hour. Why: it ran 35 times on 2026-11-09 for 375 minutes. The
maintainer picked "Hourly" at 00:33 (topic too-many-tests).
Then (2026-11-13 03:13, test-before-release): a release waits for the full suite. The runner runs it on the commit
before it tags and publishes. A red run releases nothing, and its failures come back as bug items as before. The
hourly run and the night's run after a release go. Was: ship first, then the tests job on the newest release once an
hour, and the full suite at night. Why: the full suite now takes 14 min (v1.374.29, 02:11-02:25). It is not the 44 min
of the Python and headless Chrome days this rule was made for. A changed-files run takes 6-10 min. The maintainer,
03:08: "a test job should just run before the release and release should wait for it, this is a rudiment from before
python to rust migration", then 03:13 picked "Full suite every release".
Then (2026-11-13 03:20): the release is a chain on the release mark (bug-freeze-line, 2026-11-09). When a release is
due, the bugs above the mark finish; bugs queued after it wait for the next release. Then the full suite runs on
main's head. Its failures go to the tests lane and are fixed. The suite runs again, and green releases. One run covers
every lane's commits since the last release. A test still red after its fix item failed twice is parked. The runner
writes a waiting topic for it in `dev/topics/` (the test, both failed fixes, their logs). The dev chat reminds the
maintainer of it with the other open topics, so the chain never stops unseen (the maintainer, 03:20). Why: the
maintainer, 03:16: "features release waits for tests run, tests run waits for bugs to finish", then 03:18: "existing
bugs finish, tests run, failed tests are fixed, tests green, release is a go".
Then (2026-11-13): built as that chain (`dev/board-window/src/ship/suite.rs`). A push keeps its bump in
`state/.release-kind` and releases nothing. The hourly cut is the one release, with one suite for every lane's
commits. The changed-files pick of the tests job is gone, so every run is the whole workspace. The suite's 14 min is
over the 10 min goal of "The suite has a budget", and the goal stays. Each release now waits about 14 min, and the
ship lock is held through it.
Then (2026-11-15 15:03). No hourly cut. A cut is due when a feature waits on main unreleased. With no feature, it is
due when the oldest unreleased fix of a shipped file is 24 h old. The newest tag must still be 1 h old. The watchdog starts
the chain only when nothing it waits for is left, so no "release waits" line each hour. Why: on 2026-11-14 the
hourly line started 17 cuts and 4 released. Topic cron-settings, the maintainer, "your picks".

Then (2026-11-17): the host changed, and pr-watch's own repo lives on the github.com copy. Its workflows are disabled,
so the tests job still runs on this Mac.
