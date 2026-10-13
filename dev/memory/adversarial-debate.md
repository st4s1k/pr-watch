---
name: adversarial-debate
description: The maintainer allows adversarial debate (a critic fork and a rival-designer fork) on designs whenever it helps
metadata:
  node_type: memory
  type: feedback
  originSessionId: c7cdd110-a014-4fda-b157-4295ea080e34
  modified: 2026-10-09T15:56:00.389Z
---

For a design the maintainer leaves to Claude, run an adversarial debate when it helps: two forks in parallel, a critic
(what breaks, what conflicts with DECISIONS, real-use failures) and a rival designer (a better shape, cost, defaults),
both read only, then merge their points into the spec and say what changed.

**Why:** 2026-10-09, on the My tickets design: "I'll leave it up to you to improve and brainstorm about it", then
"feel free to use adversareal debating whenever you see fit". The debate turned up the draft PR first, the guard hook,
one session per story and the claim before any PR exists (specs/mytickets.md).

**How to apply:** for bigger designs only, not small fixes; Opus forks ([[opus-only]]); then the usual mockup and
queue path ([[settle-before-queue]]).
