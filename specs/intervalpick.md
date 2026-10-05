# The check interval: one small button inside the chip

The maintainer: "can we maybe collapse the time picker for the check interval somehow? it takes a lot of space and on
mobile breaks the layout"; picked the button inside the chip ("I like the inside button") and "the menu seems too
wide" (fixed in the approved look). Approved mockups: ~/Workspace/pr-watch-tools/mockups/interval-B-desktop.png and
interval-B-phone.png, with the changes below (no hand, lowercase manual, no check column).

- The six preset buttons (#presets: Manual, 1m, 5m, 15m, 30m, 1h) go; the health chip ends with a small pill button
  "every 1m ▾" (Manual: "manual ▾"), grey-bg, 12.5px, no wrap. No hand icon anywhere in it.
- Its menu: narrow (width: max-content), right-aligned under the pill, plain items "manual" (hover: "Only when you
  press Check now"), "1 min", "5 min", "15 min", "30 min", "1 hour": no icons, no check-mark column, nothing ticked
  (the maintainer: "ditch the hand emoji, lowercase manual ... no need for the checkmark column, it's just a picker,
  the result is visible after it's picked"); only a hover/focus highlight. It stays inside
  the screen at phone width (flip or shift when it would cross an edge). Keyboard: Enter/Space opens, arrows move,
  Enter picks, Escape closes; a click outside closes. The choice does what a preset button did (same request, same
  prompts: manual asks first when the guard holds PRs, the countdown restarts, the page shows the change at once).
- A value that is not a preset (e.g. 120 s from Settings) shows as "every 2m".
- The menu-bar panel keeps its own compact row (unchanged) unless it breaks the same way; Settings keeps its field.
- The guided tour's stop for "Manual and the interval presets" points at the pill (update its text).
- Tests: the pill's text for 60/300/0/120; the menu picks 15 min → config 900 and the pill says "every 15m"; Manual
  from the menu; Escape and outside click close; at 390 px the menu is inside the viewport and nothing scrolls
  sideways (shoot.py look at phone width); every theme's contrast.
