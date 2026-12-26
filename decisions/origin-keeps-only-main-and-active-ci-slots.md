---
name: origin-keeps-only-main-and-active-ci-slots
date: 2026-12-26
section: how-we-build
state: in force
---

# Origin keeps only main and active CI slot branches (2026-12-26).

`origin` holds only `main` and the fixed CI slot branches that runners reuse (`ci/check/own-1` through `ci/check/own-6`, `ci/check/ship`, `ci/check/train`, `release-build/trial`). Every temporary remote branch pushed by a runner, cloud session, or helper is deleted once its run ends. The watchdog prunes any other stale branch left on `origin`.

Was: the fixed `own` slot list had only `ci/check/own-1` and `ci/check/own-2`.

Then (2026-12-26): expanded the fixed `own` CI slots from 2 to 6 (`ci/check/own-1` through `ci/check/own-6`). That matches the 6-car merge train so waiting commits pre-check in parallel on Linux CI.

Why: on 2026-12-26, 751 leftover cloud and scratch branches sat on `origin` beside `main`, hiding real work and slowing fetches. Keeping `origin` clean is a hard rule rather than a manual sweep later.

Downside: a failed cloud or scratch run whose branch is pruned cannot be checked out by branch name after cleanup. Keep active debugging work locally or under a named topic instead.
