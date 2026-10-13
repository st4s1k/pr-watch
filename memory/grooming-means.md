---
name: grooming-means
description: "Groom the queue" = check every queued item (Queue, Bugs, inbox) against the latest decisions; delete or merge what disagrees
metadata:
  type: feedback
---

The maintainer, 2026-10-13: "grooming the queue means checking that all items agree with the latest decisions, some
may be deleted, some may be merged". Ordering is not grooming: runner/groom.py keeps the order by itself.

**Why:** a day of decisions (Jira moves, auto mode, no points cap, ticket wins) leaves older items describing the old
behaviour; a builder then builds the wrong thing.

**How to apply:** read every item in the runner's WORK.md copies (../pr-watch-dev, ../pr-watch-bugs) and the inbox
against DECISIONS.md and the day's yeses; drop with `inbox/remove-<name>.txt`, re-add a changed one with queue-add.py
within 10 minutes of its removal (applied both or neither). Do it after a day of decisions, unasked. Related:
[[queue-order]], [[settle-before-queue]].
