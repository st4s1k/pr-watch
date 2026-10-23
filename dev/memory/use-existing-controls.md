---
name: use-existing-controls
description: "never start hidden guards or watcher loops; operate through the existing controls (dev board, PR Watch's UI, run-queue.sh), and fix the control when it falls short"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 05594dfd-33c3-4ce3-ac14-0dc36daa50a3
  modified: 2026-10-23T22:34:26.797Z
---

No hidden guards: no background loop, cron or watcher of my own that acts on the runners, usage or PR Watch. Use the controls that exist (the dev board's cards, PR Watch's pages, `run-queue.sh` commands); when a control cannot do what is needed, fix the control and have the maintainer set it.

**Why:** the maintainer, 2026-10-24, after I ran a background loop that would stop the runners at 98.5 % of the week while the board's "kept for your own work" box could not take 1.5: "next time don't create hidden guards, try to operate with existing (T)UI controls". A hidden guard is invisible on the board and outlives what anyone remembers.

**How to apply:** limit, stop or schedule through the board or the app; if the setting is missing or broken, queue/build the fix to the control first. Related: [[no-hidden-timers]], [[board-depends-one-way]].
