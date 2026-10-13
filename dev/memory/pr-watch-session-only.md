---
name: pr-watch-session-only
description: "The pr-watch session works on PR Watch only; other projects (ticket board, ticket-workflow) get their own folder and session"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 6dd661e2-509d-4908-a7e6-b38a6b17a9f8
  modified: 2026-10-05T09:55:42.770Z
---

This session (opened in ~/Workspace/pr-watch) is for PR Watch and its dev tools only. Work outside PR Watch's domain gets its own folder and is built from a session opened there; here, at most write its handover spec.

**Why:** the maintainer (2026-10-05), when the ticket board mod was being built from here: "separate responsibilities, the devboard is for pr-watch development", "this is not a pr-watch domain task, so it shouldn't be in it's tools", "the goal is to move ticket board development to another session and keep this session for pr-watch only".

**How to apply:** pr-watch-tools holds only what builds PR Watch (runner, devboard, specs of queue items). The ticket board lives in ~/Workspace/pr-watch/plugins/ticketboard (SPEC.md there). Don't spawn agents from here for non-PR-Watch work; point the maintainer to a session in that folder. See [[no-rushed-deletes]].
