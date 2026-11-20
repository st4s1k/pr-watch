---
name: no-long-parking
description: "parked items go stale; settle each one soon, by unparking, folding into its owner item, or removing"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 4b598917-eded-4920-a80b-d84b76d90884
  modified: 2026-11-20T00:14:56.455Z
---

A parked item never waits long. Each time the queue is reviewed, settle every parked item: unpark it (rewrite what blocked it), fold its rest into the item that owns it, or remove it.

**Why:** the maintainer, 2026-11-20: parked things "become stale, outdated". The two parked then had waited 8 and 18 days on a mockup and on the Windows work.

**How to apply:** a park waiting on a mockup gets three lines and a yes instead. A park waiting on another item becomes a line in that item, and the park is removed. Related: [[machine-always-moves]], [[queuing]].
