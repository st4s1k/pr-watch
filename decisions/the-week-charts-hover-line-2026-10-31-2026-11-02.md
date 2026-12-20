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
Why: the maintainer asked for a full-width horizontal dashed hover line showing the hovered percentage on the axis in the week-used color (tools item week-hover-line). On 2026-10-31, they clarified it tracks the horizontal hover value without clipping at 100 % or stretching the axis to infinity. On 2026-11-02, they approved shipping both pictures.
