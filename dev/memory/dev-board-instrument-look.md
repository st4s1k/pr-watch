---
name: dev-board-instrument-look
description: "The dev board window is a technical instrument, dense like Blender or IntelliJ, not a web UI with big buttons and round corners"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 537d8f00-a76e-40c0-bc9a-86c5ee164bc4
  modified: 2026-10-29T22:00:41.536Z
---

The dev board window (dev/board-window, egui) is styled as a technical instrument, like Blender or IntelliJ: dense rows,
small flat buttons, small corner radius, labels and values at text size, no big display numbers, no web-style pills.

**Why:** the maintainer, 2026-10-29, on the first live window: "too much spacing in the runner ... some fonts are
excessively big", "I want compact content, but padding around and inside cards", then "remember this devboard is not
web UI where we need big buttons and very round corners, it is a technical instrument, have you seen for example
blender or intellij to use this styling of spacing and labels and buttons?"

Then, the same night, on the colours and structure: "you did a beautiful job with colors, looks modern, but also seems
like things are not clearly separated, blend together, there's no structure seems like, take a look at egui website".
So keep the colours, and separate things the way egui's own demo (www.egui.rs) does: framed panels with a header
strip, visible 1 px separators, facts in aligned two-column grids with striped rows, framed groups, tables with a
header row.

**How to apply:** every window mockup or item starts from IntelliJ's new UI and Blender as the reference (see
[[reuse-tested-designs]]): about 13 px text, 22 px rows, 20–22 px buttons with radius 3, 16 px icons, panels with an
8 px inside padding. egui's own defaults are already close; don't inflate them. The PR Watch app's page is a different
thing and keeps its own look.
