---
name: optimizations-first
description: "From 2026-10-15 only the tools runner builds, for the token optimizations (plan/build split first); feature and bug runners and the tests job stay paused until it ships"
metadata:
  type: project
---

2026-10-15 21:4x the maintainer: "pause all runners except optimizations, I want to start conserving tokens as soon as possible", then "keep an eye on the usage card it's limits, make sure we ship optimisations". The week was at 87 %; the pause line stands at 37 % (builds pause at 88 %, the last 12 % for the maintainer's Friday work, lasting to about Fri 17:50); builds go on from Sun 20:00 (no pause in the last 12 h).

**Why:** cheaper builds (Opus plans, Sonnet builds: [[plan-build-split-check]]) should be in place before the other runners spend more.

**How to apply:** keep PAUSED-queue, PAUSED-bugs and PAUSED-tests in dev/state until the plan/build split ships; watch the tools build for a park (rebase it at once, [[tools-hand-commits-park]]) and the week against the pause line; once it ships, resume the bug and feature runners on its settings and tell the maintainer in one line. Related: [[usage-conservative]].

2026-10-15 22:0x: the maintainer said "yes" to the same split in PR Watch (Settings › Model per review: "Planning a ticket" and "Building a ticket"; the session restarts with --resume on the building model at Build it). Queued pinned first in the feature Queue (inbox 01-ticket-plan-build); the feature runner resumed with pause-at before "With Build by itself on, a ready plan has no Build it button", so it finishes its cut-off item (subtasks made yours), builds this one, then pauses. After it ships: set the maintainer's own config to planning Opus · high, building Sonnet · high.

2026-10-15 22:0x: the maintainer turned the pause line off (state/gate.json); nothing holds the runners at 88 % now. Read gate.json, not this line.
