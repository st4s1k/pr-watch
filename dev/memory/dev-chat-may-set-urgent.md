---
name: dev-chat-may-set-urgent
description: "The dev chat may make queue items urgent when needed, and owns moving work along while the maintainer is away"
metadata:
  node_type: memory
  type: feedback
  originSessionId: de58d2a7-6464-48d8-a793-986bd13e2ef3
  modified: 2026-12-07T20:30:01.550Z
---

The dev chat may set a queue item to urgent when it needs to (the maintainer, 2026-12-02: "I allow you to make items urgent if needed"). While away, the dev chat is responsible for root fixes and for things moving along ("not superficial fixes, root fixes", "I'm going away, you're responsible", "also responsible for things moving along"). Work the maintainer wants done now is built here by an agent, not only queued ("if you need to implement it, do it here with an agent").

**Why:** a fix that only patches the words (a skill line) left a job PR wrong; the maintainer wants the cause fixed and wants work to keep moving without them.

**How to apply:** for a blocker, build it here with a `build` agent, push to main, then check the case is fixed. Use urgent for queued items that hold job work, or that hold up the whole machine. Run it as `QUEUE_BY=dev-chat prw-dev run priority <lane> <id> urgent`; without `QUEUE_BY=dev-chat` the command says "only the maintainer sets urgent" (seen 2026-12-07). Write a "Went with" line in away.md. See [[initiative]] and [[plan-by-owner]].
