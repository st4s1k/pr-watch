---
name: create-mod-check-line
description: "create-mod's check.sh last line \"ALL CHECKS PASSED\" is read by the ticket board and devboard; changing it needs a heads-up to ticket-board"
metadata:
  node_type: memory
  type: project
  originSessionId: e6e0b41e-e185-4d21-aed3-dcf2f21b931c
  modified: 2026-10-07T16:28:13.354Z
---

~/.claude/skills/create-mod/assets/template/check.sh ends with "ALL CHECKS PASSED". The ticket board (~/Workspace/pr-watch/plugins/ticketboard,
v0.25.0, 2026-10-07) keeps that exact line because create-mod expects it.

**Why:** the ticket-board session, 2026-10-07: "If you change the line, change it in create-mod and devboard first, and then I'll follow."

**How to apply:** any change to that line (e.g. a writing-std pass): change create-mod and devboard first, then tell the
ticket-board session. Related: [[writing-std-on-ship]].
