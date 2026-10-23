---
name: grooming-means
description: "Groom the queue" = check every queued item (Queue, Bugs, inbox) against the latest decisions; archive (never delete) or merge what disagrees
metadata:
  type: feedback
---

The maintainer, 2026-10-13: "grooming the queue means checking that all items agree with the latest decisions, some
may be deleted, some may be merged". Ordering is not grooming: the groom (run-queue.sh groom) keeps the order by itself.

**Why:** a day of decisions (Jira moves, auto mode, no points cap, ticket wins) leaves older items describing the old
behaviour; a builder then builds the wrong thing.

**How to apply:** read every item in the runner's WORK.md copies (../pr-watch-dev, ../pr-watch-bugs) and the inbox
against DECISIONS.md and the day's yeses; drop with `inbox/remove-<name>.txt`, re-add a changed one with run-queue.sh queue-add
within 10 minutes of its removal (applied both or neither). Do it after a day of decisions, unasked. Related:
[[queue-order]], [[settle-before-queue]].

**Never fully drop (the maintainer, 2026-10-23):** "never fully drop items, make sure they're archived or something".
A dropped or merged-away item keeps its full text, date and reason in the queue's archive, so it can come back. Why:
the 10-23 tools groom dropped "click a day on the usage chart" and nobody could find it later.

**When (the maintainer, 2026-10-19):** "groom the queues every time a new item is added, build and bugs go together,
tools are another thing, groom it only when a tool item is added to the queue". Shipped as the tools item "The queues are groomed each time an item is added": a groom session runs by itself
after each add; no grooming by hand after an add.
