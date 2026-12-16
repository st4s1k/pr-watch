---
name: the-panels-first-line-holds-only-its-buttons-one
date: 2026-10-02
section: product
state: in force
---

# The panel's first line shows its status, interval pill, and Check now; longer status messages wrap on a full line below (2026-12-16).

Was: The panel's first line holds only its buttons, one line; the state has a line of its own under a thin line, in full.

It wraps to a second line when long, never cut with …. The interval button says only the interval, and the
hours stay in its menu. Opening the panel says "Updating…" until fresh data comes, 3 s at most, never an old "data
from".
Why: the maintainer sent the panel with "data from 07:01" over three lines and the pill cut ("every 1m · 08:00–2…").
Then the state was cut in 8 of 13 states, and on the sheet: "I like the separate line for the text, but needs a
delimiter line under the top row with buttons". The dot stays on the first line of a wrapped state, the words under
the first word: "the red dot is going places".

Then (2026-12-16): the maintainer picked Option B ("Menu bar popover mockup - B", `~/.pr-watch-dev/mockups/menubar-popover/sheet.png`). Line 1 now holds the status dot and short age on the left, beside the interval pill and Check now on the right. Outside working hours, the pill shows the moon icon and `until HH:MM`. Longer status messages or errors still wrap in full on a dedicated line below without `…`.
