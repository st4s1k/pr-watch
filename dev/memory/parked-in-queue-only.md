---
name: parked-in-queue-only
description: "parked items live only in dev/queue/parked/<lane>/ on the queue branch, never as lists in WORK.md or dev/work.md"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 1439f6f5-5d87-4fb9-9fe0-8692c70bc943
  modified: 2026-10-27T00:39:02.395Z
---

The maintainer, 2026-10-27: "I don't want parked items in work.md, I want them in queues parked". WORK.md's
"Waiting for the maintainer" test lines and its "Later (parked)" list (move-outs, public copy, Rust) were moved into
dev/queue/parked/<lane>/ that night.

**Why:** one place to see and unpark everything, on the board's Parked cards; WORK.md lists went stale (21 lines
pointed at files that no longer existed).

**How to apply:** anything set aside (a long-run idea, a failing test waiting on a rule, a cut item) becomes a parked
item file with its "Parked: <time> · <why>" line, never a WORK.md bullet. Deleting parked items needs the maintainer's
word ([[no-rushed-deletes]]); `queuedir remove` cannot find parked files, so use `git -C dev/queue rm` + `queuedir sync`.
