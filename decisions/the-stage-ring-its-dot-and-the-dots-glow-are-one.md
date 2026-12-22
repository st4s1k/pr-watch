---
name: the-stage-ring-its-dot-and-the-dots-glow-are-one
date: 2026-10-08
section: product
state: retired
---

# (Retired 2026-12-22) The stage ring, its dot and the dot's glow are one SVG.

The ring's arcs, the blue dot and its glow are drawn in
one SVG. The glow is an SVG filter (feDropShadow, 6 px as the CSS glow was, an id of its own per card). No second SVG,
no box over the ring, no CSS filter. Why: on 2026-10-08, seeing v1.113.0's Review ring off-center again, the maintainer asked to merge the dot and circle into one composed SVG element. A dot of
its own, a box and then a second SVG with a CSS glow, sat half a pixel aside in the app. Since look A (2026-10-09) no
row draws the ring. It went with the rows' stage line. The page grows by 452 bytes, so dashboard_bytes is raised by
that much.

Retired (2026-12-22): the ring, which no row draws any more, and the web page it was drawn on. Nothing replaces it.
