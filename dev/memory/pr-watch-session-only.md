---
name: pr-watch-session-only
description: "Since 2026-10-13 the ticket board is built from the pr-watch-dev sessions, in the same repo; no session of its own"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 6dd661e2-509d-4908-a7e6-b38a6b17a9f8
  modified: 2026-10-05T09:55:42.770Z
---

Since 2026-10-13 the ticket board (plugins/ticketboard) is built from the pr-watch-dev sessions. The maintainer, after
the move: "from now on I'll work on ticketboard from pr-watch-dev, no need for another session, given that we have the
same repo". This replaces 2026-10-05's rule that the ticket board gets its own folder and session ("separate
responsibilities, the devboard is for pr-watch development").

**How to apply:** take ticket board work here; follow plugins/ticketboard/CLAUDE.md for it (its own check.sh, version,
DECISIONS.md, made-up names in tests; it changes together with skills/ticket-workflow's "What the ticket board reads").
Don't ask the maintainer to open a ticket board session. See [[ticketboard-joins-tools-queue]], [[no-rushed-deletes]].
