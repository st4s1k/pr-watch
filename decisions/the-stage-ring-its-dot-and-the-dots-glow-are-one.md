---
name: the-stage-ring-its-dot-and-the-dots-glow-are-one
date: 2026-10-08
section: product
state: in force
---

# The stage ring, its dot and the dot's glow are one SVG.

The ring's arcs, the blue dot and its glow are drawn in
one SVG. The glow is an SVG filter (feDropShadow, 6 px as the CSS glow was, an id of its own per card). No second SVG,
no box over the ring, no CSS filter. Why: the maintainer (2026-10-08), on v1.113.0's Review ring: "offcenter again",
then "how about instead of using two elements in ui, a dot and a circle, you make it one composed element?". A dot of
its own, a box and then a second SVG with a CSS glow, sat half a pixel aside in the app. Since look A (2026-10-09) no
row draws the ring. It went with the rows' stage line. The page grows by 452 bytes, so dashboard_bytes is raised by
that much.
