---
name: other-agents-agents-md
description: Gemini (Antigravity) and other non-Claude agents work on pr-watch by the root AGENTS.md; keep it in step and check their work
metadata:
  node_type: memory
  type: project
  originSessionId: e7061a57-db39-4637-80b3-9e6db0f4902c
  modified: 2026-10-26T09:10:25.909Z
---

Since 2026-10-25 the maintainer also runs Gemini in Antigravity (their $20 Gemini plan) on this repo, by the root
`AGENTS.md` (the open AGENTS.md convention, so any coding agent reads it). It reads the hand-over, CLAUDE.md, WORK.md,
DECISIONS.md and `dev/memory/`, builds while the runners are stopped, releases through `./dev/run-queue.sh release` or
the watchdog, and writes its lines into `dev/notes/resume-here.md`'s Now block.

**Why:** Claude usage ran out (week at 100 %, API credit spent); the maintainer: "it should be able to inform you
about what it changed".

**How to apply:** at a session start, read its lines in the hand-over and check its commits since the last session
(the maintainer: "Carefully check what Gemini has done since yesterday"). When a rule here changes (queues, release,
commits, pictures), update `AGENTS.md` in the same push. Related: [[decisions-not-memory]], [[check-agent-claims]].
