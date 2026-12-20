---
name: items-live-only-in-the-queue-folders-work-md-keeps
date: 2026-10-27
section: how-we-build
state: in force
---

# The rules for building live in BUILDING.md, and items only in the queue folders (2026-10-27).

Queued, parked and done items are files under `dev/queue/` (the `queue` branch). WORK.md and dev/work.md list none of
them, and the runners write neither. Why: the maintainer wanted parked items kept in parked queues, leaving only rules in work.md. 21 stale "Waiting" lines had pointed at files gone since the folder move. Then (2026-10-27): WORK.md is the one rules file for every
builder, Claude or not. AGENTS.md keeps only what is special to non-Claude agents and points to it, keeping one rules file. Then: the kinds are defined once there, and order the queue with the sizes. The kinds: bug (broken,
lies, or needed a person to step in), behaviour (works differently), feature (new), docs (words only), polish (looks
only). No extra tag for "removes an intervention". Then (2026-11-03): a sixth kind, parity (Rust does what the old app
did), sorts right after bug. Every Rust item that copies the old app carries it, so copy work and real bugs read apart
(items-kind-parity), as approved by the maintainer.
Then (2026-11-17, the dev chat added it): WORK.md is renamed BUILDING.md and keeps only "Rules for building"; its "Resume
here" went, as the queues, `dev/topics/` and the dev tools' page say it. Was: Items live only in the queue folders;
WORK.md keeps only "Resume here" and "Rules for building" (2026-10-27).
