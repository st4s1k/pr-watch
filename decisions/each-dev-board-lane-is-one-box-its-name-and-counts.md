---
name: each-dev-board-lane-is-one-box-its-name-and-counts
date: 2026-10-25
section: how-we-build
state: in force
---

# Each dev board lane is one box, its name and counts in the top border (2026-10-25).

"╭─ ▾ FEATURES  ● building
· 4 waiting · 7 done · 0 parked ─╮", its four cards (In flight, Queue, Done, Parked) inside, a blank line between
lanes; a folded lane is its box's two border lines. It costs 4 columns of row text (76 to 72 at 80 columns). Why:
the maintainer suggested using cards instead of header titles with a line, then picked option B for the lane box on
~/.pr-watch-dev/mockups/lane-cards/{narrow,wide}.png.

The counts are followed by the sum of the waiting items' costs in % of the week, priced for the model that builds
them (2026-11-27). A split item counts once, at the price of one build and one review at the item's size,
while it waits (the dev chat added this on 2026-12-01, and the same day changed it from one build for each part not yet
built, since one session builds all the parts). The Lanes title adds up the lanes' sums and
shows them the same way.


Then (2026-12-01, 04:00). One session builds all parts left, so a building item counts its parts after the running one at one build each, and a waiting one counts every part left. The review is not counted yet, since no log keeps its cost per size.
