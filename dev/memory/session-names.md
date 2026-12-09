---
name: session-names
description: "Session names: this chat = pr-watch-dev always; ticket board names ticket sessions <title number>-<repo>; agreed live-session rule"
metadata:
  type: reference
---

This chat = pr-watch-dev, always. Nothing renames it: no topic, hook, or /rename by me; a hook setting `sessionTitle` for it = bug, remove. Topic named in replies + its file only. Why: 2026-11-06 a topic hook renamed it "away", "never rename this session".
Ticket board renames its session to story title number + repo ("API-023-api"); no number → Jira key. Renames on a board pick, "Start the workflow", typed "/ticket-workflow KEY"; never on messages, branch switch, resume (ticketboard/hooks/rename.ts, 2026-10-10).
Live session rule (agreed 2026-10-10 ticket board, dev board, PR Watch): pid runs; its start matches the session file; `ps` state has no E, doesn't start w/ Z (1 `ps -o pid=,lstart=,stat=` call, LC_ALL=C); 1 row per session id, the one updated last; repeated live names add folder, then open time.
