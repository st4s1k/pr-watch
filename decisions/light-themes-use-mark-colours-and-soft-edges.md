---
name: light-themes-use-mark-colours-and-soft-edges
date: 2026-12-24
section: product
state: in force
---

# Light themes use mark colours on charts and dots, and soft edges on tabs and controls (2026-12-24).

Charts, legends, and status dots paint with each palette's bright `*_mark` graphic colours instead of darkened 4.5 to 1 text inks. Reference lines like Calendar use the soft guide colour so they stay behind live data.

The `Week used` line and its dotted estimate share one traffic-light colour. Use `green_mark` when behind or on calendar, `amber_mark` when ahead within the gate, and `red_mark` when over the gate or full.

In light themes, picked tabs use the light panel fill with a soft hairline edge. Hovered tabs use the soft hover fill with a hairline edge, never a charcoal outline. Form inputs, off switches, and box buttons derive their 3 to 1 edge against `panel` and `bg` only, never against `selected` or as pure black.

Why. On 2026-12-24, light-theme charts, tabs, and controls looked muddy and dark. Dark text inks and `selected`-darkened borders made chart lines blend and turned amber dots brown. The maintainer approved the light-theme mockups (`~/.pr-watch-dev/mockups/light-theme-calm/light-comparison.png`, `spring-comparison.png`, `week-states-light-dark.png`) and asked the dotted estimate to match the usage line colour.
