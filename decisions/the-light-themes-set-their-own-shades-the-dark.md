---
name: the-light-themes-set-their-own-shades-the-dark
date: 2026-10-21
section: how-we-build
state: in force
---

# The light themes set their own shades; the dark ones keep the mixes.

Light, GitHub Light, Ocean Breeze and
Spring give each surface (bands, My PRs, Merged, side sections) a 1 px inset edge in the theme's `--edge`. The edge is
flat, with no shadow. The opened card's well takes it too (`--well-edge`). The switch is on solid green with a white
knob, off an outlined track with a grey knob (`--knob-off`). No glows. The lit flow line is solid green. The running
step is a crisp ring (2 px panel, then a blue ring). A running dot is a ring without blur. Reviewing now has a 3 px
blue top edge instead of the wash. The step's sweep is the theme's blue. Titles are darker than the text, faint and
muted grey reach 4.5:1 on the surface and the opened card, controls 3:1. The dark themes render as before, because
their tokens are the shared defaults. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: "how light themes
suck for some reason, maybe
because we started with dark theme and made them light".

Then (2026-12-17): the light themes have a colour rule of their own in the Rust window too. A hovered row steps toward the theme's line colour, not toward black, and stays quieter than the picked row. Section heads and the opened card take the theme's side colour. The picked view on the left rail has its own colour. Dots, edges and chips use a second, brighter colour set, because a mark needs 3:1 and a word 4.5:1. Tests hold these steps. Spring is white, so thin lines part its panes, not shades.
Why: the port from the old web page lost this decision. One formula made the light and the dark themes. Light hovers and heads became grey slabs, and all colours were then darkened to stay readable on them.
