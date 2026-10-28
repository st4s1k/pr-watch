# Claude Code bug report: pictures left behind

What the board sees: the Usage card's chart is an Image that Claude Code puts on the terminal (Ghostty).
When the layout moves (a card opens or folds, the pane scrolls or resizes), the old picture stays painted.
Pieces of the dotted lines and the area then sit over other cards (2026-10-27 screenshot: over the Bugs title).

What we think: Claude Code places the picture and never deletes the old placement. The board has no way to
delete it: it only gives an Image and its position.

What we tried: the picture was inside an overlaid (absolute) box with a hit layer. We moved it into the
normal flow and overlaid only the hit layer (board 1.80.11). Not seen on a real Ghostty from here.

Ask: delete a picture's placement when its Image is removed, moved or scrolled out of view.
