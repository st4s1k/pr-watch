---
name: the-dev-board-reads-the-state-in-rust-inside-the
date: 2026-10-29
section: how-we-build
state: in force
---

# The dev board reads the state in Rust, inside the window (2026-10-29).

The window reads dev/state, the queue
folder and the logs itself (serde_json). It keeps the read in memory and reads a file again only when it changes.
`git fetch` and the usage call run on their own timers and never hold a read or a button. Was: the window ran
`node dev/devboard/progress.mjs --json` every 2 s, about 8.5 s a read, most of it `git fetch` (10 s) and the usage
call (2.7 s). The cost, said to the maintainer, is about 5,700 lines to port, roughly 5 % of a week. The runner uses
30 of the board's TypeScript files and keeps them until it moves, so the same reading exists in two languages for
now. The board-only TypeScript goes when the maintainer says so. Why: on 2026-10-29, the maintainer asked to drop TypeScript and use serde_json and Rust, picking Rust reader now.
The window looks like a technical instrument, as Blender and IntelliJ do. It has dense rows, small flat buttons, a
small corner radius and figures at text size. Its sizes come with the mockup's yes. Why: on 2026-10-29, the maintainer noted the devboard is a technical instrument rather than a web UI with big buttons and round corners.
Then (2026-10-30), its sizes, from the mock (branch tools/board-window-tighter-mock, commit 670f4fa42). One type
size, 13 pt. Titles semibold. No display figures (Usage's figures are label and value rows in a striped grid).
Controls and table rows 22 pt. Buttons 7 pt side padding. Corners 3 pt. Icon buttons 16 pt in a 22 pt square. Pills
17 pt high. A card's body 8 pt padding, 6 pt between cards. Notifications is not drawn with nothing new. The runners'
share bar fills its card. Settings is one row for each runner when its card is wide enough (measured), two when it
is not. Three fixes. (1) No framed box inside a card's body. Usage's figures, chart and "Builds may use" lines sit
straight in it, split by hairlines. So do the Runners card's Watchdog row, Waiting on the side, In flight and
Settings' credit rows. (2) The title row is 26 pt, so the 22 pt Pause and Stop get 2 pt above and below. (3) Flat
sections. The board is one surface, the window taking the card body's graphite (no darker window colour). A card is
a section whose title row has the same fill as its rows, with no title-bar fill and no frame. There is a hairline
between sections. The header bar has no outline. Side-by-side columns are parted by a 24 pt gap with one hairline in
it (with the gap alone, Stop and "Usage" ran together). Two leftovers, fixed in the build. The amber "Builds wait for
room" callout loses its box and is a flat amber line. A lane's title row gets a little space above its In flight row.
Why: on 2026-10-30, the maintainer approved the mockups with two fixes. When cards looked like nested windows, they picked flat sections and asked for a new picture first, then approved fixing the two leftovers on `670f4fa42`.
Then (2026-11-13, 16:28). A press stays on screen until its command answers, and 1.5 s after: a read that began
before it never paints the old state back. After about 200 ms a running press greys its button, and its answer wakes
the reader. The read gets fast: fewer `git` calls, the slow ones off the reader. The app keeps its own press guard,
and the htmx cards bring it along. Why: presses looked lost or reverted, as reads took 2 s or more and replaced the
press (topic slow-press). On 2026-11-13, the maintainer asked why buttons lagged, then picked A, B, C, a greyed button, and no change in the app.
