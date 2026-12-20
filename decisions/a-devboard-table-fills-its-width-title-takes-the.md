---
name: a-devboard-table-fills-its-width-title-takes-the
date: 2026-11-13
section: how-we-build
state: in force
---

# A devboard table fills its width: Title takes the rest, Name is at most 200 px (2026-11-13).

Every devboard table
refills its width each frame. Title is not resizable and takes what the other columns leave. Name is at most 200 px,
cut with "…" and shown whole on hover. "Waits for" has the same 200 px cap (2026-11-15). Other columns keep their fitted width. A cut text draws its backticks as
code, so a queue Title and the In flight title show no backtick marks. The Topics list shows a topic's title
without its `**`. Why: on 2026-11-13 a lane's Queue table ended at about 60 % of the lane's width.
Title was cut by "…" with free space on its right. At 01:16 on 2026-11-13, the maintainer asked to expand tables horizontally and cap narrow columns at 200 px. Title uses the rest (tools item nested-table-width).
Then (2026-11-15, 12:29). A Parked row with a long reason squeezed Title to about 70 px, so the maintainer approved capping "Waits for" at 200 px too ([parked-name-1]).
Then (2026-12-03). Queue, Done, and Parked tables carry `Model`, `Effort`, and `Est.` or `Used` after `Size`, each at its fitted width.
