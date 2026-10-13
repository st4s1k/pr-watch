---
name: mytickets-on-ship
description: "My tickets follow-ups — the Jira move is confirmed (add its Why line); when \"Your instructions\" ships, integrate ticket-workflow with the maintainer"
metadata:
  node_type: memory
  type: project
  originSessionId: c7cdd110-a014-4fda-b157-4295ea080e34
  modified: 2026-10-09T20:29:35.589Z
---

1. The one Jira move (To Do → In Progress when Build it starts, shipped in v1.145.0) is confirmed. The maintainer,
   2026-10-09 23:40: "it's good to update jira status". Add it as a Then line to the DECISIONS entry "Start on a
   ticket: one PR Watch session per story …" once no build touches that entry (the "story's subtasks in order"
   part was building then and edits it).
2. ticket-workflow joins only when "Your instructions" (My tickets part 4) ships. The maintainer, same time: "ok when
   ships then we'll integrate". Then, together with the maintainer: add ticket-workflow under Start in my session
   and/or as rules (Settings › Tickets). State 2026-10-12: part 4 shipped (v1.150.0, v1.151.0); ticket-workflow is
   in Your instructions as a skill for every repo; Start in my session has no skill picked (asked the maintainer). Clashes found (push, ticket vs decision record,
   Jira): queued 2026-10-12 "a skill taken as rules only adds checks" (maintainer: "add extra checks only ok").
   No "replace pr-implement" option: Start in my session is the full-workflow path.

**Why:** both answers came while builds were running, so they could not go into the repo at once.

**How to apply:** check WORK.md In progress; act on 1 when that build is out, and on 2 when part 4 is released, and
tell the maintainer. Spec: dev/specs/mytickets.md. Related: [[writing-std-on-ship]].
