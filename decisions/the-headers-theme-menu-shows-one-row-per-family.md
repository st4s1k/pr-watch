---
name: the-headers-theme-menu-shows-one-row-per-family
date: 2026-11-10
section: product
state: in force
---

# The header's theme menu shows one row per family, and Settings shows the families as wide tiles, three to a line.

Was: The theme pickers show one row of families. The header's menu has one row per family, with its swatch,
name and hint. The row also has its Light · Dark · Auto buttons, only the modes it has. Settings › General has one row
of family tiles. A tile shows a swatch split light | dark when it has both, and a ring marks the chosen one. Names
wrap, never cut. Under the tiles is one Mode control for the chosen family, its missing modes greyed with why ("Cosmic
is dark only"). Another family keeps the mode in force when it has it, else takes its first. The page grew by about 12
KB for them (`dashboard_bytes` raised).
Why: the maintainer picked mockup B (`~/.pr-watch-dev/mockups/specs/themepick-accepted.png`), then for Settings: "figure out an elegant
solution ... don't take too much vertical space, don't stack them vertically" (`~/.pr-watch-dev/mockups/specs/themesettings-accepted.png`).
Then (2026-11-10): the General tab of Settings shows the six families as wide tiles, three to a line. The swatch fills
the tile to its top, left and right edge, and the name sits under it. The Mode control stays under the tiles. The
header's menu does not change. Why: the maintainer, 2026-11-10 16:46, "I don't like how themes are displayed here",
then 16:55, "I like wide titles, but how about we remove the padding around the preview top, left right?", then picked
"Panel 2, flush" on the mockup. Queued app theme-wide-tiles (queue 10c7a1b5c).
