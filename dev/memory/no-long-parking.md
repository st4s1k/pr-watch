---
name: no-long-parking
description: "Parked items go stale; settle each soon: unpark, fold into owner item, or remove"
metadata:
  node_type: memory
  type: feedback
---

Parked item never waits long: at each queue review settle every parked item: unpark (rewrite what blocked it), fold its rest into its owner item, or remove.
Why: 2026-11-20 parked things go stale + out of date; the 2 parked then had waited 8 + 18 days (a mockup, the Windows work).
How: park waiting on a mockup → 3 lines + a yes instead; park waiting on another item → a line in that item, park removed. Related: [[machine-always-moves]], [[queuing]].
