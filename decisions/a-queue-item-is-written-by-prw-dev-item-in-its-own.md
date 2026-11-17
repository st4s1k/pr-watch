---
name: a-queue-item-is-written-by-prw-dev-item-in-its-own
date: 2026-11-10
section: how-we-build
state: in force
---

# A queue item is written by `prw-dev item` in its own session, never by hand in the dev chat (2026-11-10).

Writing an item is planning, because the item decides what gets built. The dev chat hands `prw-dev item` the
maintainer's words, their yes and the mockup's path. Its session checks the queue for overlap, writes the item in
queue-add's form, runs `prw writing check` and queues it. It runs on the plan model and effort that the devboard's Settings hold for the item's lane and size, with no
row of its own. With no size handed over it takes M. The agent type `queue-edit` goes once the command is
built. Until then the dev chat sends every item to `queue-edit`. The mockup or three lines and the yes stay in the
dev chat, before anything is queued.
Why: on 2026-11-10 the dev chat wrote two items by hand. One had the wrong kind and went in VIP with no yes. The
maintainer, 16:18: "creating items, is planning - agreed? how about we delegate that to the prw-dev, with
appropriate planning model". Then "Yes, prw-dev item" (item-writer-1), and at 16:19 "should use planning model in dev settings".
Topic: `dev/topics/item-writer.md`.
