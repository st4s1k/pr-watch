---
name: auto-mode-refusals
description: "What this repo's auto mode refuses (Jira writes for ticket sessions; an agent's push to main) and allows (landed commits to main, remote cloud branch deletes)"
metadata:
  type: reference
---

In this repo's auto mode (2026-10-16):
- Jira writes on a ticket session's behalf (jira-comment.py) are refused, even on the maintainer's yes: give the
  maintainer the `! python3 ~/.claude/skills/jira-ticket/jira-comment.py ...` line to run.
- Pushing a landed commit to main (`git push origin <branch>:main`) is allowed. An agent's push to main may be refused
  by auto mode (2026-10-23); the dev chat pushes it only on the maintainer's word.
- `git push personal --delete cloud/...` goes through (refused in the morning of 2026-10-16).
- Releases are cut through `./dev/run-queue.sh release` (AGENTS.md), never by hand.
