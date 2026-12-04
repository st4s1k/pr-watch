---
name: every-state-moves-towards-something
date: 2026-12-04
section: how-we-build
state: in force
---

# Every state moves towards something. A card that waits names who moves it next, and a wait with no mover is an app bug.

Every card and every runner state moves towards a next step on its own.
- A card that waits says why it waits and who moves it next. A bare "failed" or "waiting" with no mover is never enough.
- A wait with no mover is a bug in the app or the tools, never a step for the maintainer to clear by hand.

Why: the maintainer's rule of 2026-11-11, settled in `DECISIONS.md` on 2026-12-04 after a pushed app item stayed under In flight with a bare red "Check failed" while the release waited on a frozen tests-lane item whose test already passed on main.
