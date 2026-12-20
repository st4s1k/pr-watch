---
name: a-features-api-is-typed-and-its-own-tests-check
date: 2026-10-06
section: how-we-build
state: in force
---

# A feature's api is typed, and its own tests check the types.

Each move-out types its feature's api as it
moves: types on each function's arguments and answer, for the Mac's Python 3.9. Its tests fail a function without
types and run pyright, a fast Python type checker, on its modules (`tests/typecheck.py`; docs/development/architecture.md, "Typed
contracts"). pyright runs on this Mac only and is never shipped. The app still needs nothing installed.
Why: on 2026-10-06, the maintainer approved all parts of the plugin architecture spec. Its typed contracts set up
pyright with the first move-out, on this Mac only, never shipped. Health was the first (`bin/health/`).
