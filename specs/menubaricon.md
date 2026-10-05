# The menu-bar icon says paused and shut down

The maintainer (2026-10-01): "when it is powered off or paused I want an appropriate icon in the menu bar, with an
indicator in the corner of the main icon". Today (`menuBarIcon()` in app/PRWatch.swift) paused, shut down and Manual
only grey the glyph (`appearsDisabled`); a critical error adds a small red dot top right; the number of your-turn PRs
follows the glyph. Accepted look: ~/Workspace/pr-watch-tools/specs/panel-accepted.png, row 7 (real size in a dark and
a light menu bar, then 4x).

Build:
- Paused: the glyph dimmed, with an amber badge (a round dot with two dark pause bars) in the bottom right corner.
- Shut down: the glyph dimmed, with a red badge (a round dot with a white power symbol) in the bottom right corner.
- Critical error: its red dot top right, as today, also together with a badge (paused and an error: both).
- Manual: dimmed, no badge, as today. Running: the plain glyph. The your-turn number stays after it in every state.
- The badges keep their colours in both menu-bar appearances (not a template image), with a thin ring in the menu
  bar's colour so they read on the glyph; the glyph itself still follows the menu bar's text colour.
- The glyph follows the macOS menu bar, never the dashboard theme (the maintainer: "the icon shouldn't follow the
  theme, but the os theme, cause if the menu bar is white, I want the icon to be black independent of what theme I've
  chosen"): drawn at draw time in the status button's appearance (labelColor / a template where no badge), as today;
  the app never sets NSApp.appearance from the theme. Only the badges keep fixed colours.
- The status item's tooltip says the state ("PR Watch: paused since 21:50", "PR Watch: shut down").
- Tests: test_app's source assertions for each state's drawing call (badge kind per summary: paused, off, critical,
  both); the summary carries what the icon needs.
- DECISIONS.md: "The menu-bar icon follows the menu bar, never the theme; paused and shut down show a corner badge
  (amber pause, red power), a critical error its red dot." Why: the maintainer's words above.
