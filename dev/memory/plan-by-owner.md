---
name: plan-by-owner
description: "Plan a fix by who owns the action (correct, consistent, organic), never by what refused it; no workarounds; beautiful modular code"
metadata:
  type: feedback
---

Before proposing or queuing a fix, find who owns the action by DECISIONS. The fix is correct (that owner does it), consistent (like the owner's other actions) and organic (through the code that already does such actions). Widening a guard, relaying to another session or a side door is a workaround.

**Why:** 2026-11-09 I queued "let the build session's guard allow `gh pr edit`" for a refused chat ask, but DECISIONS 73d4f29c0 already lets the card chat act on its card. "What is conceptually correct, consistent and organic."

**How:** each option and queue brief names the owning DECISIONS entry first. queue-add refuses an item with no Follows line, and .claude/agents/dig.md says the same. Code should be beautiful, modular, "a blessing to read" (BUILDING.md "How to build", DECISIONS "The code is types with methods").
