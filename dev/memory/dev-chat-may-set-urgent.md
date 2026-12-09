---
name: dev-chat-may-set-urgent
description: "Dev chat may make queue items urgent when needed (QUEUE_BY=dev-chat) and owns root fixes + moving work along while the maintainer is away"
metadata:
  node_type: memory
  type: feedback
  originSessionId: de58d2a7-6464-48d8-a793-986bd13e2ef3
  modified: 2026-12-07T20:30:01.550Z
---

Dev chat may set a queue item urgent when needed (2026-12-02 "I allow you to make items urgent if needed"). Away: responsible for root fixes + things moving ("not superficial fixes, root fixes", "I'm going away, you're responsible", "also responsible for things moving along"). Work they want now is built here by an agent, not only queued ("if you need to implement it, do it here with an agent").
Why: a patch of words (a skill line) left a job PR wrong; they want the cause fixed + work moving w/o them.
How: blocker → build here w/ a `build` agent, push main, check the case is fixed. Urgent for queued items holding job work or the whole machine: `QUEUE_BY=dev-chat prw-dev run priority <lane> <id> urgent` (w/o it: "only the maintainer sets urgent", seen 2026-12-07). Write a "Went with" line in away.md. See [[initiative]], [[plan-by-owner]].
