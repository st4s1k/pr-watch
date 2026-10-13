---
name: tools-local-only
description: pr-watch-tools moves into the pr-watch repo as dev/ with its full history (2026-10-13); the old local-only rule is over
metadata:
  node_type: memory
  type: project
  originSessionId: e6cf8865-9518-457f-9361-c1c55e7b8b64
  modified: 2026-10-13T17:02:37.947Z
---

The maintainer, 2026-10-13: "I want to be able to continue development from any github host or machine, so
pr-watch-tools has to become part of the repo", then "Keep every commit" (asked: fresh copy or full history).
This replaces 2026-10-05's "pr watch tools has no repo, only local, let's keep it that way".

Plan: tools move into pr-watch as `dev/`, history kept (git mv into dev/, then merge --allow-unrelated-histories).
The app never ships dev/. The current files are cleaned of company and personal names (WORK.md "Rules for building")
and this Mac's paths become relative to the clone. History is not rewritten: github.example.com is the company's own
host, and the public copy is a later filtered export (WORK.md "Later"). Machine-local parts stay ignored (state,
inbox, sessions, mockups, usage readings). A setup script makes the build folders and the runner's launch agent.

Same day: the runner's 12 work folders group under <parent>/pr-watch-work/ ("yes group them"); this memory folder
moves into the repo as dev/memory, cleaned, linked by setup.sh ("In the repo"); two Macs' runners take turns by a
lock ref on origin ("Lock on origin", tools queue item 7). The ticket board moves in too, as plugins/ticketboard
with history, and ticket-workflow as skills/ticket-workflow with the company parts in a local TEAM.md ("One source").

**How to apply:** until the move ships, the old folder ~/Workspace/pr-watch-tools still runs. After it, every
~/Workspace/pr-watch-tools path in memory, skills and docs means <pr-watch>/dev. Keep the old folder as the archive
until the maintainer says to delete it ([[no-rushed-deletes]]). Related: [[tools-queue]], [[board-depends-one-way]].
