---
name: sidebar-narrow
description: on the dev board (a sidebar), compact means narrow; rows and lines are cheap, width is short
metadata:
  type: feedback
---

In the dev board, "compact" means less width, not fewer lines: the board is a sidebar that scrolls vertically.
Prefer more lines with aligned columns over packing several values onto one wide line.

**Why:** 2026-10-16, SETTINGS card mockups: I called the one-line-per-runner layout "compact"; the maintainer: "we
mean by compact different things, I was thinking about horizontal space, cause in a sidebar it's limited, and we have
scroll, that's why A for me is more compact, tighter".

**How to apply:** board layouts keep lines within about 80 columns; stack values under column heads rather than
widening a line. Related: [[look-direction]], [[preview-before-visual-builds]].
