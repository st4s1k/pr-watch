---
name: dev-board-instrument-look
description: "The devboard (egui window, prw-dev) is a dense technical instrument like Blender or IntelliJ; how to judge a layout; name it 'the devboard'"
metadata:
  node_type: memory
  type: feedback
  originSessionId: e50e8572-cead-4447-8f79-895730fe7f2d
  modified: 2026-12-06T21:41:00.191Z
---

## Look

Since 2026-12-06 the devboard's panes take the app's widgets and theme from prw-ui (the Then in decision "The app's look has one page of rules", item `the-devboard-s-panes-draw-with-the-app-s`). The maintainer wants the developer edition to work like the standard edition. Until that item lands, the rules below hold. Its picture yes shows each pane before and after.

The devboard (dev/board-window, egui) is a technical instrument. It has dense rows, small flat buttons, small radius, text-size labels, no big display numbers, no web pills. Start every window mockup from IntelliJ's new UI and Blender ([[reuse-tested-designs]]). Use about 13 px text, 22 px rows, 20-22 px buttons with radius 3, 16 px icons, 8 px panel padding. Keep egui's defaults. Separate things as egui's own demo does. Use framed panels with a header strip, 1 px separators, aligned two-column grids with striped rows, tables with a header row. The PR Watch page keeps its own look.

**Why:** 2026-10-29 "too much spacing ... not web UI where we need big buttons and very round corners, look at blender or intellij", then "things are not clearly separated, take a look at egui website".

## Judging a layout

Look before measuring. Check alignment on a shared edge. Switches at the end of their labels zigzag. Check table lines too. Row lines meeting a divider read as a spreadsheet, so give each control its own box with a gap. Compare two pictures only in the same theme (2026-11-07 a "blue checkbox" was the default theme). Add alignment and boxes to every ux-check next to distance (2026-11-07 Settings two columns, A rated on distance, B won).

## Name

Say "the devboard", never "the board window" or "the window". The program is `prw-dev`, the folder `board-window` stays a code path (2026-10-30, 2026-11-04).

## Marks, not lines

The pause mark and the release mark sit on the row where the hold starts. That row and all under it are held. Never call them a line or draw a line row (2026-11-09 19:41).

In a dense single row, the known idiom wins over a new one: a count is "Label  −  n  +" with 22 px buttons. Small stacked arrows are hard to hit, left and right arrows read as paging, and boxes, segments, dropdowns and sliders do not fit the row. 2026-11-22, Workers stepper: I picked a Blender field; the maintainer: "only C works in a single row and on this size ... everything from D-E is stupid".
