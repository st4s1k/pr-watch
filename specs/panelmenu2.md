# The panel's picker menu gets the dashboard's pieces

The maintainer (2026-10-03): "seems like the menu panel is missing some stuff we added to the picker popup"; on the
render: "one row rule is too rigid", then "revert" (the wrap; one line per list again), then "the preview has two
examples, I like the second". Build the panel's menu to the RIGHT example (16) of `specs/panel-menu2-accepted.png`
(the left one is the panel today); the DOM and CSS used: `specs/panel-menu2-accepted.js`. It replaces P2
(`specs/panel-picker-accepted.png`) for the panel.

- Row 1: "Working hours", its switch, and at the right the times as the dashboard's time fields (`<input
  type="time">`, no arrows), compact: "08:00 – 19:00". Hours off: the times hide; "off: the same at any hour".
- A divider; "During hours" and "After hours" (hours off: "Check every"), each with its choices on ONE line under it:
  manual 1m 5m 15m 30m 1h as plain words, the one in force lit, then the duration field "– h –– m" (in force: a green
  outline; the picker says "every 2h"), built here (the item "The status pill" was dropped on 2026-10-03: "let's go back to the current implementation, forget our experiments"), the duration's rule under its minimum as the other settings' rules show it.
- 280 px wide, right-aligned under the joined shape; the same behaviour as the dashboard's menu (a choice or a
  duration saves at once; esc or a click outside closes).
- The dashboard's own menu stays as it is today.
- Tests (pages, the panel at 300 px): the rows and their order; every list on one line with nothing past the menu's
  edge; the time fields; the duration field saves and shows on the picker.
