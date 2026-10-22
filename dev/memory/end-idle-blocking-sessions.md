---
name: end-idle-blocking-sessions
description: "Ending an idle PR Watch session with nothing open, when it blocks work, is mine to do; tell after, never ask"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 50bac7b8-ce22-4f12-9d57-90813826990d
  modified: 2026-10-19T22:19:06.815Z
---

When a PR Watch session (e.g. a fix session) is idle with nothing open and blocks other work (Auto-fix's three
places, 2026-10-20 #107 blocking #110), end it myself and say so in one line after. Its worktree stays; a new one
starts on new work.

**Why:** the maintainer, 2026-10-20: "why me, was this session working on something important?" Asking about a
step that costs nothing wastes their attention. Their "not now" on ending idle sessions was about a review-session
feature, not a one-off unblock.

**How to apply:** check it has nothing open and is idle first; a session with work left still needs the
maintainer. An auto-mode block afterwards is not a reason to ask them. Related: [[workaround-not-wait]],
[[sessions-decide-simple-choices]].
