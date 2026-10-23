---
name: decisions-not-memory
description: "a maintainer decision goes into DECISIONS.md the same day; a memory note never holds a decision alone, or groom never checks items against it"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 46415179-672f-4f61-8a92-d86a40061060
  modified: 2026-10-22T19:39:24.437Z
---

A pivotal decision is written into DECISIONS.md the day it is made, never only into a memory note. From then on, new
work follows the new way: no building the old way first and rewriting later.

**Why:** the "dev side becomes TypeScript" plan (2026-10-06) lived only in dev/memory/plugin-architecture.md. Groom
checks queued items only against DECISIONS.md, so for two weeks tools items kept extending Python beside TypeScript
twins, and the queue-folder part 2 took 138 min and 35 files (2026-10-22). The maintainer: "when I added new items to
queues I expected them to follow the latest decision"; "instead of doing it the old way and then rewriting it, it
should've been building the new way from then".

**How to apply:** when the maintainer settles something, add its DECISIONS line at once (or in the queuing agent's
brief, landed the same day, not when the item builds). When a memory note records a direction ("long run", "from now
on"), check that DECISIONS.md has it too. Related: [[grooming-means]], [[plugin-architecture]], [[clean-code-owner]].
