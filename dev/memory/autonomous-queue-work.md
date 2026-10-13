---
name: autonomous-queue-work
description: "When asked to implement the WORK.md queue, keep going item after item without stopping to ask"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 21bee1ae-0c72-4649-8d6e-f8f12cadcf70
  modified: 2026-09-26T00:10:33.349Z
---

When the user says to implement the queue, work through it automatically: build, review, full tests, push, next item. Make sensible choices and report them afterwards instead of stopping to ask.

**Why:** the user said "automatically, don't stop for me" (2026-09-26) after being asked several questions in a row.

**How to apply:** run independent items side by side in their own worktrees; keep answers short (the user's CLAUDE.md style); still show previews for purely visual choices ([[preview-before-visual-builds]]), but don't block on them if told to proceed.
