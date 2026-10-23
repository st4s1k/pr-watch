---
name: auto-mode-refusals
description: "release.sh allowed since 2026-10-16 17:40 (rule Bash(bin/release.sh:*)); Jira writes for ticket sessions refused; remote cloud branch deletes work"
metadata:
  node_type: memory
  type: reference
  originSessionId: 50a049d0-202a-40ba-b9e0-b79c37395c3a
  modified: 2026-10-16T11:16:10.481Z
---

In this repo's auto mode (2026-10-16):
- `bin/release.sh` runs: the maintainer added the allow rule `Bash(bin/release.sh:*)` (.claude/settings.json). Run it
  as `RELEASE_TESTS=true bin/release.sh vX.Y.Z` (never without: it runs the full suite and loaded the Mac to 151 on
  2026-10-20, failing a session's latency test) from the clean worktree ../pr-watch-work/release (this checkout has dev notes uncommitted).
- `git push personal --delete cloud/...` now goes through (refused in the morning).
- Jira writes on a ticket session's behalf (jira-comment.py) are refused, even on the maintainer's yes: give the
  maintainer the `! python3 ~/.claude/skills/jira-ticket/jira-comment.py …` line to run.

Pushing a landed commit to main (`git push origin <branch>:main`) is allowed. Remote Control (/rc) was hidden while
~/.claude/settings.json set ANTHROPIC_BASE_URL to the rtk proxy; rtk was removed 2026-10-16 ([[rtk-removed]]).
- release.sh needs its folder on a branch that tracks origin/main (detached HEAD fails "no upstream"): in ../pr-watch-work.noindex/release use `git checkout -B release origin/main && git branch -u origin/main` (2026-10-23). An agent's push to main may be refused by auto mode; the dev chat pushes it only on the maintainer's word.
