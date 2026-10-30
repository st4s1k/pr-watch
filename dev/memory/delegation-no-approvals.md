---
name: delegation-no-approvals
description: "The maintainer wants delegated work unattended (no approval prompts) and no connecting chores for them (no sign-ins, no tokens)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 44518655-046e-4d42-bdd9-ded930c27493
  modified: 2026-10-30T16:22:54.445Z
---

The maintainer, 2026-10-30, after the first Antigravity trial in T3 Code sat on "Waiting for approval": "I don't want
any approvals blocking work", then "I also don't want to participate in the process of connection if it's possible,
passing tokens around and stuff".

**Why:** a task that waits on a click does not run while they are away; sign-ins and keys cost them a context switch.

**How to apply:** prefer delegation paths that need nothing from them: `agy` (Antigravity's command line) is already
signed in on this Mac (2026-10-30, `agy -p` answered in 4 s). Anything that changes permissions is theirs to set, so
when a step from them is unavoidable, ask once, in one line, with the exact step. Related: [[dev-chat-role]],
[[usage]], [[auto-mode-refusals]].
