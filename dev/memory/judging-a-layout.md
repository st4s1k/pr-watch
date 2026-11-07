---
name: judging-a-layout
description: "Before picking a layout variant, look at it for alignment and for table lines; controls are boxes, not spreadsheet cells"
metadata:
  node_type: memory
  type: feedback
  originSessionId: eee66012-2b7f-4a8b-8943-4481a78f4fff
  modified: 2026-11-07T00:23:00.356Z
---

Judge a layout by how it looks before how it measures. Check two things first:
- **Alignment.** Do the controls line up on a shared edge? Switches that sit wherever their label ends zigzag and look untidy.
- **Table lines.** Row lines that meet a column divider read as a plain spreadsheet grid. Controls are separate things: give each its own box with a gap, not shared lines.

**Why:** 2026-11-07, Settings two columns. I relayed the agent's pick A (divider line, label then switch, row lines across) on distance alone. The maintainer liked B (each pair in a box, switches at the box's right edge) and said "A looks ugly can't you see why?", then "and also connected lines as if it's a basic table".

**How to apply:** in every ux-check of a mockup, add a line on alignment and on lines and boxes next to the distance rows. Related: [[talking-to-the-maintainer]] (open and read the picture first).

Before calling two controls different, check that both pictures use the same theme. On 2026-11-07 at 03:30 I sent a
build agent to "fix" a blue checkbox in the repo card. It was the default theme's blue; the green one came from a
picture in the green theme.
