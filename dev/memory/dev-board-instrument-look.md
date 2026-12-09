---
name: dev-board-instrument-look
description: "Devboard (egui window, prw-dev) = dense technical instrument like Blender/IntelliJ: sizes, how to judge a layout, say 'the devboard', marks not lines, count stepper idiom"
metadata:
  node_type: memory
  type: feedback
  originSessionId: e50e8572-cead-4447-8f79-895730fe7f2d
  modified: 2026-12-06T21:41:00.191Z
---

## Look

Since 2026-12-06 devboard panes take app widgets + theme from prw-ui (Then in decision "The app's look has one page of rules", item `the-devboard-s-panes-draw-with-the-app-s`): maintainer wants developer edition to work like standard edition. Until it lands the rules below hold; its picture yes shows each pane before/after.
Devboard (dev/board-window, egui) = technical instrument: dense rows, small flat buttons, small radius, text-size labels, no big display numbers, no web pills. Window mockups start from IntelliJ new UI + Blender ([[reuse-tested-designs]]). ~13 px text, 22 px rows, 20-22 px buttons radius 3, 16 px icons, 8 px panel padding. Keep egui defaults; separate as egui's demo does: framed panels w/ header strip, 1 px separators, aligned 2-col grids w/ striped rows, tables w/ header row. PR Watch page keeps its own look.
Why: 2026-10-29 "too much spacing ... not web UI where we need big buttons and very round corners, look at blender or intellij", then "things are not clearly separated, take a look at egui website".

## Judging a layout

Look before measuring. Check alignment on a shared edge: switches at end of labels zigzag; check table lines too; row lines meeting a divider read as a spreadsheet → each control its own box w/ a gap. Compare 2 pictures only in the same theme (2026-11-07 "blue checkbox" = default theme). Add alignment + boxes to every ux-check beside distance (2026-11-07 Settings 2 columns: A rated on distance, B won).

## Name

Say "the devboard", never "the board window"/"the window". Program `prw-dev`; folder `board-window` stays a code path (2026-10-30, 11-04).

## Marks, not lines

Pause mark + release mark sit on the row where the hold starts; that row + all under it held. Never call them a line, no line row (2026-11-09 19:41: called pause mark a line, proposed a release line row).
Dense single row: known idiom wins: count = "Label  −  n  +" w/ 22 px buttons (stacked arrows hard to hit, left/right arrows read as paging, boxes/segments/dropdowns/sliders don't fit). 2026-11-22 Workers stepper: I picked a Blender field; maintainer: "only C works in a single row and on this size ... everything from D-E is stupid".
