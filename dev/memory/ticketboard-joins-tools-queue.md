---
name: ticketboard-joins-tools-queue
description: once the ticket board installs from Setup's Extras (PR Watch queue, "Setup's Extras can install ticket-workflow and the ticket board"), its work goes in the tools queue, built by the tools runner, shown on Tools done
metadata:
  type: project
---

The maintainer, 2026-10-13: "yes" to "once the ticket board installs from Setup's Extras, its changes matter to
people using it: should ticket board work then join the tools queue, the tools runner building it and Tools done
showing it?". Until then a pr-watch-dev session builds it by hand in plugins/ticketboard ([[pr-watch-session-only]]).

**How to apply:** when that Extras item ships, queue a tools item: the tools runner builds items for
plugins/ticketboard there (its own check, its version bump), and Tools done names them. Then plugins/ticketboard's
CLAUDE.md says to queue in dev/work.md. Related: [[tools-queue]], [[build-small-tools-here]].
