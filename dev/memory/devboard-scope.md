---
name: devboard-scope
description: "The dev board (/devboard mod) shows only the development pipeline (runners, builds, tests, queue, releases, usage, dev sessions); not the installed PR Watch's sessions, not service work"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c8362272-de32-453a-8836-8e77c5846b9b
  modified: 2026-10-06T12:09:43.290Z
---

The dev board is only about the development pipeline: the runners, builds, tests, the queue, releases, usage, and
Claude sessions in the pr-watch development folders. The installed PR Watch's own sessions (reviews, private reviews,
channels, its timer) are the app at work, not development: off the board since 2026-10-06 (the maintainer: "why do we
track PR Watch (the app) sessions? it is not related to the development pipeline"). The maintainer's own work
(service-repo sessions, the ticket board) stays off it too, or at most one count line.

**Why:** 2026-10-05, the maintainer: "why does my devboard show sessions unrelated to the pr-watch?", then on a Stuck
row for "review → jobs has no answer": "it doesn't have anything to do with pr-watch and the channel is in
use", "devdashboard is only about PR watch".

**How to apply:** any new devboard block or Stuck rule: ask whether a development-flow step is behind it; the app's
own work or the maintainer's own work stays out. Built as boardstate.related() (pr-watch and pr-watch-* folders only). Related: [[observer-during-live-use]].

Only one board: the /devboard pane. 2026-10-06 the maintainer chose to keep the pane over a fullscreen web page,
because two boards means drawing every change twice. Don't offer a web dev board again; for more room, the pane in its
own terminal window, fullscreen layout, dock dragged wide.

Recorded in DECISIONS.md (2026-10-22).
