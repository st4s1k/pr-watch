---
name: plan-by-owner
description: "Plan a fix by who owns the action (correct, consistent, organic), never by what refused it; no workarounds"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c2af30fa-83e9-4b2b-9c2e-7c2fb0a98d2f
  modified: 2026-11-09T12:54:52.931Z
---

Before I propose or queue a fix, I ask who owns the action, by DECISIONS. The fix is correct (that owner does it),
consistent (it works like the owner's other actions) and organic (it runs through the code that already does such
actions). Widening a guard, relaying to another session or adding a side door is a workaround.

**Why:** on 2026-11-09 at 14:52 I queued "let the build session's guard allow `gh pr edit`" because a chat ask to add
reviewers was refused there. DECISIONS 73d4f29c0 already said the card chat acts on its own card with the maintainer's
authority. The maintainer, 14:53 and 14:54, asked for "what is conceptually correct, consistent and organic" and said
"this kind of thinking".

**How to apply:** each option and each queue brief names the owning DECISIONS entry first. The dig agent's rules say
the same (.claude/agents/dig.md). queue-add will refuse an item with no Follows line. Related: [[queuing]],
[[least-code-same-features]], [[reuse-tested-designs]].

The same holds for the code itself. The maintainer, 2026-11-09 14:54: the code should be beautiful, structured,
composed and modular, "a blessing to read". WORK.md "How to build" has the rule for builds, next to DECISIONS
"The code is types with methods".
