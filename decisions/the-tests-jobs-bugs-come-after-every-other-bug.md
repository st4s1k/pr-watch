---
name: the-tests-jobs-bugs-come-after-every-other-bug
date: 2026-10-09
section: how-we-build
state: retired
---

# (Retired 2026-10-29) The tests job's bugs come after every other bug.

Replaced by "Bugs have their own queue and
their own runner, and run before features". An item "<test> fails on vX.Y.Z." sorts after the bugs people
see, whatever its size (runner/groom.py rank()), so a bug report never waits behind a batch of failed tests.
Why: on 2026-10-09, with 18 test bugs ahead of a fresh report, the maintainer asked to move test bugs to the bottom.
