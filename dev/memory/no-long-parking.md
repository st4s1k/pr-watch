---
name: no-long-parking
description: "Parked items go stale; settle each soon: unpark, fold into owner item, or remove"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 4b598917-eded-4920-a80b-d84b76d90884
  modified: 2026-11-20T00:14:56.455Z
---

Parked item never waits long: at each queue review settle every parked item: unpark (rewrite what blocked it), fold its rest into its owner item, or remove.
Why: 2026-11-20 parked things "become stale, outdated"; the 2 parked had waited 8 + 18 days (a mockup, the Windows work).
How: park waiting on a mockup → 3 lines + a yes instead; park waiting on another item → a line in that item, park removed. Related: [[machine-always-moves]], [[queuing]].
