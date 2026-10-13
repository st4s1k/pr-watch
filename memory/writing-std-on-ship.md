---
name: writing-std-on-ship
description: When the writing-std skill ships (it absorbs simple-message), point the maintainer's own writing skills at it: write-ticket, ticket-briefing, ticket-workflow, sprint-refinement
metadata:
  type: project
---

Queued 2026-10-07 (inbox 02-writing-std, spec dev/specs/writing-std.md): one rule set for
all text written for people, shipped as skills/writing-std/; simple-message moves into it and stays one release as a pointer, removed
only on the maintainer's word. pr-review and jira-ticket are changed by the build. The maintainer's own skills in ~/.claude/skills are not in the repo.

**Why:** the maintainer: "plain simple english universal rules applied to all things relating to communication,
comments, tickets, descriptions, etc.".

**How to apply:** once the release with writing-std is out, edit write-ticket, ticket-briefing, ticket-workflow and
sprint-refinement: one line "Write to the writing-std skill." (and every "simple-message" reference: ticket-workflow has four, sprint-refinement one) at the top of their writing part, drop the generic
rules they repeat, keep their templates and learned rules; back up each old SKILL.md first
(~/.claude/skill-backups/<name>-<date>/). Then tell the maintainer, and ask whether the simple-message pointer may go. Open question asked the same day: should PR
Watch's own words (screen text, help, tour, docs) follow it too, with the check in tests? Related:
[[settle-before-queue]].
