---
name: by-size-has-a-plan-row-and-a-build-row
date: 2026-11-01
section: how-we-build
state: in force
---

# By size has a Plan row and a Build row (2026-11-01).

The devboard's By size table keeps S, M, L and XL across,
centred. It has two rows, Plan (medium, high, xhigh, max) and Build (medium, medium, high, xhigh). A runner on By size
plans at the Plan row's effort for the item's size and builds at the Build row's. An old one-row setting is the Plan
row. Why: the maintainer asked for separate Plan and Build rows in By size, noting a well-planned item on max needs less build effort. They asked to center S/M/L/XL labels and approved (tools item by-size-plan-and-build-rows).
Then (2026-11-07, 15:26). Every dropdown in a column has one width. Its text is at the left and its chevron at the right
edge, so a column's chevrons line up. By size lines up with the runners' table, and its heads S, M, L and XL stand at
the left over their text. Was: each face as wide as its text, and the size heads centred.
Why: at 14:21, the maintainer asked to align chevrons in settings. The dev chat picked one width for a column over text set to the right, because a label is
read from its start. The maintainer approved the mock at 15:26.
Then (2026-11-08, 01:32). XL builds run at high, not xhigh. 10 xhigh builds cost 3.3 % of a week (3.05 M each against
0.32 M at medium). The maintainer picked it (topic week-split).
Then (2026-11-28). Each cell is a model over an effort, in the Plan, Build and Review rows. A runner's Plan or Build
model can be By size. Why: on 2026-11-27, the maintainer asked for a model picker in By size with the model above the effort in column 2. They then approved the spec with its two default tables.
