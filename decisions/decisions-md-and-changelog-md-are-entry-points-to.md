---
name: decisions-md-and-changelog-md-are-entry-points-to
date: 2026-11-17
section: how-we-build
state: in force
---

# DECISIONS.md and CHANGELOG.md are entry points to decisions/ and changelog/, one file per entry, and WORK.md's rules live in BUILDING.md (2026-11-17).

DECISIONS.md keeps its top text and one bold title line per decision,
linking to decisions/<name>.md. CHANGELOG.md keeps its top text, Unreleased, and one line per release, linking to
changelog/<version>.md. Both folders sit in the root, beside their index, as MEMORY.md sits with its notes. WORK.md
goes: its rules for building move to BUILDING.md, its tracking is the queues and dev/topics/. A Rust command does
each split once, so no session reads the big files whole.
Why: the maintainer, 2026-11-17 01:57 to 02:03: DECISIONS.md was 940 KB and CHANGELOG.md 16,230 lines, a lot to
read, and a session that opened one took in all of it. MEMORY.md as the index of memory/ was the shape to copy.
