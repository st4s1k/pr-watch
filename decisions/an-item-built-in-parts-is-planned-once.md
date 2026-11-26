---
name: an-item-built-in-parts-is-planned-once
date: 2026-11-26
section: how-we-build
state: in force
---

# An item built in parts is planned once, and its later parts reuse the plan (2026-11-26).

Part 1 of an item plans all its parts in one file. The file starts with the notes every part shares. Then it has one
section per part, in the item's part order. Beside the file the runner keeps the commit the plan was read at, the item's part list and the plan session.
Part 2 and later start no plan session. Each part's build gets the shared notes and its own section.

A later part plans again in five cases. The plan has no section for the part. No commit is kept beside the plan. The
item's part list changed. The plan's commit is gone from the repo. Another item changed a file the shared notes or the
part's section name. The plan session then edits the same file and does not start over. A build that finds the plan wrong
gets one such re-plan, as part 1 does.

Why: on the night of 2026-11-25/26, 17 plan sessions used 64 % of the night's usage. Most of them planned later parts of
items already planned. The maintainer said yes to "Plan once, parts reuse" on 2026-11-26 (topic egui-ships, [egui-ships-6]).

Rejected: a re-plan when any file the plan names changed. The item's own earlier parts change those files, so every part
would plan again. Only another item's commit counts.
