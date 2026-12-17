---
name: dev-chat-may-set-urgent
description: "Dev chat may make queue items urgent when needed (QUEUE_BY=dev-chat); in away mode it owns root fixes + keeps work moving"
metadata:
  node_type: memory
  type: feedback
---

Dev chat may set a queue item urgent when needed (2026-12-02). Away mode: it's responsible for root fixes, not surface ones, + for things moving along. Work the maintainer wants now is built here by an agent, not only queued.
Why: a patch of words (a skill line) left a job PR wrong; the cause gets fixed + work moves w/o the maintainer.
How: blocker → build here w/ a `build` agent, push main, check the case is fixed. Urgent for queued items holding job work or the whole machine: `QUEUE_BY=dev-chat prw-dev run priority <lane> <id> urgent` (w/o it: "only the maintainer sets urgent", seen 2026-12-07). Write a "Went with" line in away.md. See [[initiative]], [[plan-by-owner]].
