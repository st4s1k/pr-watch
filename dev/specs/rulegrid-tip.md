# The rule grid's tooltip is never cut by its pane

Found by the maintainer, 2026-10-09: "tooltips get cut" (specs/rulegrid-tip-cut.png: Settings, the effective
settings grid; a "Full review" cell's tooltip runs past the pane's right edge and is cut mid-word).

## Why
`ui/rulegrid/rulegrid.js` tip() appends the tooltip inside `.rgrid` (position: absolute), 30 px right of the cell's
left edge, 330 px wide. A cell in a right-hand column puts it past the pane, and the pane's overflow cuts it.

## Expected
As the "?" tooltips do (ui/switchhelp/: one tooltip at the end of the page, so no box clips it, under its element,
above where the window has no room, kept inside the window, hidden on scroll): the grid's tooltip is placed the same
way, from the cell's box in the window; 8 px from the window's edges at most. Hover and keyboard focus show it, as now;
aria-describedby stays. One placing for both if it fits (a shared helper), not a second copy.

## Tests
- tests/test_pages.py: a right-hand cell's tooltip lies fully inside the window and is not cut by the pane
  (its box inside the window, and on top at its corners: elementFromPoint).
