---
name: a-tooltip-sits-at-the-end-of-the-page-so-no-pane
date: 2026-10-09
section: product
state: in force
---

# A tooltip sits at the end of the page, so no pane cuts it.

The "?" after a switch and the rule grid's cells show
one tooltip each, placed by `ui/tipplace/`. Each is centred under its element, above where the window has no room, and
kept inside the window. Leaving, a scroll or Escape hides it. Keyboard focus shows the grid's a frame later, after the
scroll that brought the cell into view. The page grows 723 bytes: `dashboard_bytes` raised by that alone.
Why: the maintainer (2026-10-09), on a right-hand cell's tooltip cut mid-word at the Settings pane's edge:
"tooltips get cut".
A "?" shows its words only for what the person did. That is a hover once the mouse really moved on the page, a focus
only after a key (`ui/realinput/`). The move is to another point than where it rested when the page loaded or showed.
A finger's swipe is no hover. A focus by a script or by the window shows nothing. WebKit puts a window's first focus
on the page's first "?" as a Tab would, and `:focus-visible` may match that too, so a key pressed on the page is the
test. The dashboard window also makes its web view its first responder from the start, so WebKit gives no such focus.
A tap is unchanged. The page grows about 2 KB: `dashboard_bytes` raised by that alone.
Why: the maintainer (2026-10-13): "when app restarts (from an update for example) it always shows a tooltip".
