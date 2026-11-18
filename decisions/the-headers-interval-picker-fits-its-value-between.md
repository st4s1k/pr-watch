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
--on-band wash on Ocean, the icon white, not the page's wash. Why: the maintainer, "between checks text contrast",
the picker should adjust its width to its content, "Fit the value exactly", "Queue it"
(~/.pr-watch-dev/mockups/header-interval/header-interval.png). Also "ocean breeze header button hover problem", "Yes, fold it in"
(~/.pr-watch-dev/mockups/header-hover/header-hover.png).
