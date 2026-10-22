---
name: move-outs-after-state-machine
description: "dev session, tickets' rest, Auto-push, waits, terminal move-outs wait for state machine step 6, then are planned again whole"
metadata:
  node_type: memory
  type: project
  originSessionId: b384ca41-7286-445b-b341-b60b92d6fe57
  modified: 2026-10-20T14:34:53.109Z
---

The move-outs of the dev session, tickets' rest, and wave C (Auto-push, waits, the terminal) are out of the queue since
2026-10-20: ticket state machine steps 4 to 6 rewrite that code. Texts kept in dev/parked/move-outs/after-state-machine/
(not in git). DECISIONS.md has the rule (9baec952). After step 6 ships: plan them again from the new code, whole, with
ARCHITECTURE.md's map; never re-add the old texts; a groom must not put them back (one did at 16:49 that day).

**Why:** the maintainer, 2026-10-20: "yes on the move-outs, note it somewhere, don't wanna half-ass the plugin/move-out work".

**How to apply:** when state machine step 6 ships, raise the re-plan with the maintainer; if a groom or item re-adds one
before that, remove it and point at the decision. Related: [[plugin-architecture]], [[grooming-means]].
