---
name: a-long-list-draws-only-the-rows-in-view-and-never
date: 2026-11-24
section: product
state: in force
---

# A long list draws only the rows in view, and no row ever pops in or out (2026-11-24).

Each long list of the window draws the rows that touch its view, plus one row above and one below. A row that is even
one pixel in view is drawn. A row never appears or goes while you scroll, fling or resize. One shared type does it for
every list. A row keeps its last measured height, and a row never drawn has an estimate. The scroll bar does not jump
when an estimate is corrected. Tab, the arrow keys and Next scroll the row they pick into view before they focus it, so
no row is out of reach. Every row is still in the list. This does not cut a list short, as "Every row of a list is
shown, never "and N more"" asks.

Why: the maintainer, 2026-11-24, said "other apps dont give me such freezes and stutter on scroll, feels resistant,
slack for example feels smoother, even though it's a much bigger app". The frame profile found that every pane draws all
its rows, in view or not. Only `addrepo.rs` used `show_rows`. Drawing only the rows in view cuts the time most. The cost
is that a row off screen leaves the Tab order and the screen reader's tree until it is scrolled to. The maintainer,
2026-11-24 ([virtual-1]), said "yes only if it will be seamless, if even a part of a row is visible, it should be drawn,
no disappearing on user's eyes".
