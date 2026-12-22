---
name: narrow-windows-fold-rails-keep-center-readable-and
date: 2026-12-15
section: product
state: in force
---

# Narrow windows fold icon rails, keep the center pane at least 320 px, and wrap tight rows onto two lines.

When the window is under 1100 px wide, expanded left and right icon rail labels fold without changing your saved wide choice.

The center pane keeps at least 320 px of width. If two side docks cannot both fit beside it, the newer dock stays open and the older one hides while narrow.

Top and bottom bars drop lower-priority items and cut long left text before anything collides, down to 800 px.

Split rows and fold headers use one shared `prw-ui` row helper. It clips to its box and wraps right buttons onto line two when one line is too tight.

Both app and dev panes share three width tiers: `Compact` under 360 px, `Medium` under 560 px, and `Wide` from 560 px up. These drive wrapping bars, two-line rows, and scrolling tables.

Layout tests check for zero text overlap and zero left or right edge overflow at 320, 480, 800, and 1200 px across every pane.

Why: On 2026-12-15, a narrow window with Chat open crushed Lanes to 200 px and caused overlapping headers and left-edge bleed. The maintainer asked for a root fix and chose 1A and 2A.

Then (2026-12-20): a window too narrow for an open side pane beside the center pane's 320 px is about 600 px wide. There the side pane fills the window, with "‹ Back" to the list, as Settings does under 700 px. The maintainer picked this over a pane that slides over the list and a smallest window width of 600 px.

Then (2026-12-22): the rule table in Settings, Repos & rules no longer scrolls sideways. Under its full width a rule takes two lines, so that its arrows and its × stay in view.
