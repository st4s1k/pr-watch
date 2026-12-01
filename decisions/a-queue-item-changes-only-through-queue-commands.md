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
([a new yes joins](a-new-yes-joins-a-queued-item-until-it-is-on.md)). The maintainer, 11:22: "instead of making exceptions let's review the rule and
it's edge cases"; picked "Build now" and "Hold it" at 11:32. Topic: `dev/topics/queue-edit-fold-parts.md`.
