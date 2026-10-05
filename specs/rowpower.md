# Power and Pause in their places: the dashboard row and the panel

The maintainer (2026-10-02): "put the power button to the right, and the pause button to the right of check now".
Today the dashboard's controls row is: Power (icon) | Pause (icon), Check now | Notifications | Automatic review.

Build: the row reads Check now, Pause (icon, right of Check now) | Notifications | Automatic review, then Power (icon)
alone at the far right of the row (margin-left: auto), with a separator before it only when they share a line. When the
row wraps (narrow window, phone), Power stays last. The menu-bar panel is not changed (its Power stays at the far
left of line 1, away from Check now, as accepted). The tour's controls stop names them in the new order; the docs'
pictures follow at the release. Tests (pages): the order of the row's controls, Power the last and right-aligned at
1240 px, still last at 390 px.

**The menu-bar panel too** (the maintainer, 2026-10-02): "and in the menu panel you can add a button to the right of
check now with the pause symbol and remove pause toggle". Line 1 of the panel: Power (far left, as accepted), the
status, the interval button, Check now, then a Pause icon button right of Check now (the dashboard's icon: pause while
running, play while paused, the paused one amber). A click while running asks what the dashboard's Pause asks, in the
panel's own dialog (Cancel, 1 hour, Until I resume); while paused it resumes at once. The "Pause checks" switch row
goes from the panel's menu rows (its shortcut, if it has one, moves to the button). Line 1 stays one line (the item
"The panel's top line fits in one line": the status gives way, never a button). Tests (pages, the panel at 300 px):
the button's place and icons, the question and both answers, Resume; no Pause checks switch left; line 1 one line high.

**The panel's status gets its own line** (the maintainer, 2026-10-02, on `specs/panel-statusline.png`, column A: "I like
the separate line for the text, but needs a delimiter line under the top row with buttons"). The panel's text was cut
in 8 of 13 states (column "Now"); shorter words (column B) were still cut once the Pause button is there.
- Line 1, buttons only: Power (far left), the interval button, then Check now and Pause at the right; nothing cut.
- Under it a thin delimiter line (var(--line), the panel's full width), then line 2: the status in full (dot or
  spinner, the words, "since …", "· until …", "data from …"), wrapping to a second line when long, never cut.
- The CSS and DOM move used for the picture: `specs/panel-statusline-A.js` (a starting point, not the code to ship).
- Tests (pages, the panel at 300 px): in every state of the sheet (OK, checking, slow, manual, after hours, paused 1 h,
  paused, shut down, can't reach, GitHub down, updating, old data) no text of line 2 is cut (scrollWidth ≤
  clientWidth) and line 1 is one line high; the delimiter is there. `~/Workspace/pr-watch-tools/pictures/panel-states.py` renders
  the sheet again for a look.
