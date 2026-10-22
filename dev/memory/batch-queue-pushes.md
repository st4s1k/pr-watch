---
name: batch-queue-pushes
description: "pushing WORK.md/work.md edits while a runner releases makes it clash and stop; batch queue edits, prefer the inbox"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 3aa93c84-429b-4eb7-a81d-ab6982f6beb7
  modified: 2026-10-20T22:46:55.474Z
---

On 2026-10-21 a dozen small WORK.md pushes from pr-watch-dev's agents (re-pins, item changes) in one hour made the bug runner re-cut its release several times, then stop the pinned item with "main moved under …: stopping (rebase by hand)".

**Why:** each push moves main during a runner's release cut; a WORK.md clash needs a rebase session, and a second move stops the release.

**How to apply:** new items go to the inbox (no push). Changes to items already in WORK.md/work.md: batch them into one push, and push when no release is cutting (queue.log's last lines). See [[check-queue-before-queuing]], [[tools-hand-commits-park]].
