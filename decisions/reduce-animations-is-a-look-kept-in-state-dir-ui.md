---
name: reduce-animations-is-a-look-kept-in-state-dir-ui
date: 2026-10-22
section: product
state: in force
---

# Reduce animations is a look kept in `<state_dir>/ui.json` (`motion`: `reduce` or `full`), beside the theme.

Not
set, it follows macOS's Reduce motion; the switch in Settings › General, On or Off, wins over macOS. It sets `<html
data-motion>` before the page paints (`theme.js`); common.css stops every animation under `reduce`, a spinner becomes
a still "…". It makes no Save or Undo. The review's sweep and the step line's drift move by transform, so the GPU
draws them. The clock writes an age only when its text changed.
Why: the maintainer, 2026-10-22: "let's have a reduce animations toggle for dashboard, I think those pulsating
animations might cause dashboard to lag on scroll". Measured: the sweep and the drift repainted every frame (70-80 ms
of main thread a second each); the rest cost about 1 ms.
