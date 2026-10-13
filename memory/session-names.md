---
name: session-names
description: "How the maintainer's Claude sessions get their names (ticket board: story title number + repo) and the agreed rule for which sessions are live"
metadata:
  node_type: memory
  type: reference
  originSessionId: c7cdd110-a014-4fda-b157-4295ea080e34
  modified: 2026-10-09T22:00:23.061Z
---

The ticket board renames the session it runs in to the story's title number plus the repo ("API-023-api" for
API-3937, whose Jira title starts "API-023:"); with no number, the Jira key ("API-4546-api"). It renames on a pick
on the board, "Start the workflow", or a typed "/ticket-workflow KEY"; never when a session moves on by words, PR
Watch's messages, a branch switch or a resume (ticket-board-cc, 2026-10-10; ticketboard/hooks/rename.ts).

Live session rule, agreed by the ticket board, the dev board and PR Watch (2026-10-10): the pid runs, its start
matches the session file, its ps state has no E and does not start with Z (one `ps -o pid=,lstart=,stat=` call,
LC_ALL=C); one row per session id, the one updated last; when live names repeat, add the folder ("API-013 ·
svc-jobs"), and with the same folder, when each opened. Ticket board 0.31.0/0.31.1 has it; PR Watch's is a
queued bug.

Related: [[terminals]], [[board-depends-one-way]].
