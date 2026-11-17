---
name: the-week-charts-hover-line-2026-10-31-2026-11-02
date: 2026-10-31
section: how-we-build
state: in force
---

# The week chart's hover line (2026-10-31, 2026-11-02).

While the pointer is over the Usage card's week chart, a
dashed line runs across the plot at the pointer's height. It is in the week line's own colour (grey, amber or red),
and that height's % is written on the axis in the same colour. It reaches the chart's top and bottom edges (103 %
above the 100 line, -3 % under 0). It is painted over the chart, never as a plot item, so the chart never grows with it.
Why: the maintainer, "I want a horizontal line ... dashed, whole chart width length, showing the hovered vertical
percentage value in the week used color in the percentages axis", quiz "Build as drawn" (tools item
week-hover-line); "the line showing percentage follows the horizontal axis not vertical" (2026-10-31); "don't lock
horizontal usage line indicator at 100, but also don't let it expand the horizontal axis to infinity, let it cover
all visible range", then "Ship it" on the two pictures (2026-11-02).
