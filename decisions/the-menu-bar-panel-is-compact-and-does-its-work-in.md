---
name: the-menu-bar-panel-is-compact-and-does-its-work-in
date: 2026-10-02
section: product
state: in force
---

# The menu-bar panel is compact with 3 quick switches, grouped menu rows, and a bottom power footer (2026-12-16).

Was: The menu-bar panel is compact and does its work in place.

300 px, small system type. Line 1 has buttons only.
Power sits at the far left. At the right is one joined shape made of the interval picker, then Check now at the right
edge. A thin line comes next, then the state. Four count tiles (your turn, reviewing, queued, my PRs) pick the list.
Rows act in place (hover actions, a click opens GitHub). Errors and the questions show inside it. Native-menu rows
come below (Automatic review, Notifications; Open the dashboard, Logs, Errors, Settings…; Quit in red). Only Open the
dashboard, Settings and Logs open a window.
Why: the maintainer: "this is too big for a tray app", "avoid redirecting to the main app when possible", "I like
native menu stuff"; the picture is frozen at `~/.pr-watch-dev/mockups/specs/panel-accepted.png`. Line 1 since then is at
`~/.pr-watch-dev/mockups/specs/panel-combined-accepted.png` ("I am positive on the combined button", "let's swap back check and picker"; Check
now in words: "press Check now" in the state must match the button). Its picker menu is at
`~/.pr-watch-dev/mockups/specs/panel-picker-accepted.png` P2, one line per list ("the picker popup is too bulky for the panel").

Then (2026-12-16): the maintainer picked Option B ("Menu bar popover mockup - B", `~/.pr-watch-dev/mockups/menubar-popover/sheet.png`, panels 3 and 6). Width stays 300 px. The top bar holds the status dot, age, moon or interval pill, and Check now. Four count tiles auto-pick the first non-zero tile with live rows below. Below the tiles sit 3 quick switches (`Automatic review`, `Notifications`, and `Working hours · HH:MM–HH:MM`). `Auto-rebase` and `Private review of my PRs` stay in Settings. The grouped icon menu shows `Open PR Watch ›`, then `Errors` with a count badge, `Sessions`, and `Logs`, then `Settings…`. A bottom footer holds `Shut down` and `Quit PR Watch`.
