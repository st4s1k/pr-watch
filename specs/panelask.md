# The panel: a line under the status too; its questions in the panel's own style

The maintainer (2026-10-02), on the panel after "Power and Pause in their places" (line 1 buttons, a line, then the
status): "put a delimiter line under the state line as well, and the confirmation dialog in the menu panel is too bulky,
doesn't follow the style of the menu panel".

Build:
- A thin delimiter (var(--line), full width) under the status line too, as under line 1: buttons · line · status ·
  line · the tiles.
- In the panel, a question (Quit while a review runs; Shut down while a review runs; Pause asks nothing since the item
  "One way to stop the automatic checks";
  any other ask() the panel can show) is not the dashboard's dialog: it opens inline, under line 1 (in place of the
  status line and the tiles until answered), in the panel's look: 12 px text, the question in bold on one line, one
  short muted line under it if needed, then the choices as the panel's native-menu rows (as Dashboard / Logs /
  Settings rows: full width, hover highlight, a key hint at the right where there is one: ↵ for the default, esc
  for Cancel), Cancel last. A destructive choice (Quit, Shut down) in red text. Esc or a click outside the block
  answers Cancel. No scrim, no big buttons, no shadow box; the panel keeps its size (it grows only by the rows).
- The dashboard keeps its dialogs as they are.
- Tests (pages, the panel at 300 px): Pause opens the inline block with its rows; ↵ picks the default, esc cancels;
  Quit with a running review shows its red row; the block uses the menu rows' classes (no .dialog in the panel); the
  second delimiter is there. `~/Workspace/pr-watch-tools/pictures/panel-states.py` can render the panel to look.

**The play triangle is centred** (the maintainer: "and paused triangle icon isn't centered"): the Pause button's ▶
(shown while paused) sits optically in the middle of its button, in the panel and on the dashboard (a play triangle's
box centre is left of its visual centre: draw it shifted, about 1 px at 11 px, or a path centred on its centroid). Test:
the triangle's centroid is within 0.5 px of the button's centre.

**A wrapped status keeps its dot on the first line** (seen on `mockups/panel-states/panel-states.png`, v1.55.3, state 9
"Can't reach github.example.com · check the VPN"): when line 2 wraps, the dot stands alone on a line and the words start
under it. The dot (or spinner, or pause mark) stays on the first line, beside the first words; the wrapped words line
up under the first word, not under the dot. Test: with that long text, the dot's top is on the first line box of the
text (same top within 2 px).

**The status line between two delimiters, centred** (the maintainer, 2026-10-02, on the v1.55.3 panel: "I wanted
delimiters above and below the status line, but the status line itself seems off-center"; seen: one delimiter above,
the text nearer it than the tiles below). The status band: a delimiter above and one below, both full width; the
status text vertically centred between them with the same padding above and below (e.g. 7 px each at 1x, its line
height counted once); its left edge on the same x as the Power button's left edge; the tiles start the same gap under
the lower delimiter as the band's padding. Test (pages, 300 px): the text's box is centred between the two delimiters
within 1 px, top and bottom gaps equal within 1 px, in a one-line and a wrapped state.
