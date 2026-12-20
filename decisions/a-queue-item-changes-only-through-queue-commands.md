---
name: a-queue-item-changes-only-through-queue-commands
date: 2026-11-08
section: how-we-build
state: in force
---

# A queue item changes only through queue commands, its fold parts too (2026-11-08).

The dev guard keeps refusing a
hand edit under `dev/queue/`. `queuedir replace-part` and `drop-part` change or remove one part of a fold. Both
refuse an item its lane builds now; `replace` and `join` take it
([a new yes joins](a-new-yes-joins-a-queued-item-until-it-is-on.md)). At 11:22, the maintainer asked to review the rule and its edge cases instead of adding exceptions. They picked Build now and Hold it at 11:32. Topic: `dev/topics/queue-edit-fold-parts.md`.
