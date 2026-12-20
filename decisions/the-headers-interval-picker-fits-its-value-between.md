---
name: the-headers-interval-picker-fits-its-value-between
date: 2026-10-24
section: how-we-build
state: in force
---

# The header's interval picker fits its value; "between checks" is readable on a coloured header (2026-10-24).

The
picker is as wide as its current value plus its padding and chevron, so it and "between checks" shift when the value
changes. On Ocean's blue header the words take the header's own text colour (--on-band), as the title and version.
The other themes keep --muted. The header's icon buttons (theme, notifications, settings) hover with a translucent
--on-band wash on Ocean, the icon white, not the page's wash. Why: the maintainer noted low contrast on the between-checks label, asked to fit the picker to its value, and approved queuing (`~/.pr-watch-dev/mockups/header-interval/header-interval.png`). They also folded in the Ocean Breeze header button hover fix (`~/.pr-watch-dev/mockups/header-hover/header-hover.png`).
