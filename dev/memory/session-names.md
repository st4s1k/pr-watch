---
name: session-names
description: "How sessions get their names: this chat is always pr-watch-dev; the ticket board names ticket sessions <title number>-<repo>; the agreed live-session rule"
metadata:
  type: reference
---

This chat is pr-watch-dev, always. Nothing renames it, no topic, no hook, no /rename by me. A hook that sets `sessionTitle` for it is a bug, remove it. A topic is named in replies and its file only. **Why:** 2026-11-06 a topic hook renamed it "away", "never rename this session".

The ticket board renames its session to the story's title number plus repo ("API-023-api"). With no number it uses the Jira key. It renames on a board pick, "Start the workflow" or a typed "/ticket-workflow KEY". It never renames on messages, a branch switch or a resume (ticketboard/hooks/rename.ts, 2026-10-10).

Live session rule (agreed 2026-10-10 by ticket board, dev board, PR Watch). The pid runs. Its start matches the session file. Its `ps` state has no E and does not start with Z (one `ps -o pid=,lstart=,stat=` call, LC_ALL=C). One row per session id, the one updated last. Repeated live names add the folder, then the open time.
