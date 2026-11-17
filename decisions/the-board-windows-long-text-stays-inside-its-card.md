---
name: the-board-windows-long-text-stays-inside-its-card
date: 2026-10-30
section: how-we-build
state: in force
---

# The board window's long text stays inside its card (2026-10-30).

(1) A session row on the Sessions card reads
`>_` first, then the dot, the name, the state, the path. Only the other Claude sessions have one. End is last, at
the column's right end, a filled red square that asks first. Was: Session, then End, after a name and a path that
never gave way. (2) Nothing leaves the card at any width. The path is cut first, in the middle with "…" (the whole
path on hover), down to nothing. Then the name is cut, with "…" (whole on hover). The state, `>_` and End never
leave. (3) An opened row, in Queue, Done, Parked and Later, shows its whole title wrapped, and so does the In flight
item. A closed row's cut title still ends in "…". Why: the maintainer, 2026-10-30, on a live window where long paths
pushed the state and both buttons out of the card. Quiz ">_ first, End last (Recommended)". On an opened Done row,
"not really adaptive, text doesn't wrap", "in an open item". Not reproduced in the test window. The opened Done row
wrapped at every width. The one live-only suspect, a height change dropped when no pass is left, now asks for a
repaint. Built as `board-text-in-card`.
Then (2026-10-31): a time or a date is never cut; the words before it give way first, or the line wraps (tools item
times-never-cut). Why: the maintainer's screenshots, "Resets Mon 07:…" on the Usage card and "Sat / 11: / 20" in the
week hover.
Then (2026-11-14 01:42): an opened row wraps its title in its own Title cell. It no longer repeats it as a first
line below, in every table. The Later table drops its Kept because column. The valuable field stays in the file and
shows in the opened row. Each lane header adds a grey "N later" after parked. Why: the maintainer said the repeated
title "looks duplicate", and Kept because cut titles to about 22 characters. "Yes, one item" to [later-titles-4].
