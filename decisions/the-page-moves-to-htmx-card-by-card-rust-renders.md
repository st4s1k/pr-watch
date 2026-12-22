---
name: the-page-moves-to-htmx-card-by-card-rust-renders
date: 2026-10-29
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The page moves to htmx, card by card: Rust renders each card's HTML and the page swaps it in (2026-10-29).

As a
route moves to Rust (`prw`, axum), it returns the HTML of its card or part. It is rendered from the same state and
enums the state machine keeps. The templates are minijinja's (read from files while developing, packed into the
binary in a release). The page asks for it and swaps it in with htmx (one file, vendored as Preact is today, so no
build step). The Preact part it replaces goes in the same item. Small islands stay JavaScript: the session terminals
(xterm.js), charts, drag and drop. Then (2026-10-29): no terminal island. The page only watches sessions, as HTML
("Sessions run in `prw host` and open in your own terminal"). The page stays a web page, so Tauri shows it on all
three systems and the phone keeps working. This replaces "the page in Preact TSX built by Vite" (2026-10-13, and "PR
Watch runs on Windows, Linux and macOS").

Why: on 2026-10-29, after comparing Tauri, Dioxus, and Slint, the maintainer asked about htmx in Rust and chose migrating card by card. No display logic written twice (the repo already moved the "ready" lines server-side for that, bin/myprs/ready.py). The page moves with its routes instead of in a second project. No build step.
Then (2026-10-30): the first pages are the setup screens and Settings, built in rust-install before the switch. Their
old parts (setup.html, the Settings dialog) go at the switch, not in the same item, because the old app still reads
them. See "The first run is one screen, two when something blocks, and Settings holds the rest".
Then (2026-10-30): the templates are minijinja's, read from files while developing, not askama's, which compiles them
into prw ("The pages' templates are minijinja's, read from files while developing and packed into the binary in a
release"). Was: templates checked when the code compiles (askama).
Then (2026-11-07): the card moves start after the session screen, the My PRs card first, since five waiting look
items belong to it. The fifteen later items marked for their card's htmx move come back with their card. Why: quiz
pick, 2026-11-07 02:11, "Yes, My PRs first (Recommended)".
Then (2026-11-12): the My PRs card moves in six parts, its state first. `prw` works out each card's state
(`myPrs[].mineState` in `/api/status`), and the page only reads it. Then come the band and the closed row by htmx,
and the opened card's parts. Last come the ticket groups, the merged list and the tour's sample. Why: about 25 page
parts draw the card and seven chained page functions work out its state, more than one build can move.
Then (2026-11-12): until a card's last page part goes, the page puts the HTML `prw` answers in place itself. It asks
with `api.html` and draws with `inPlace.put`, and no htmx attribute asks for the card yet. The part that moves the
card's last page part gives htmx the swap, which for My PRs is part 9. A card's fold is a row of the `memory` table
from the first part that draws its row (`fold.mine.<repo>#<number>`). Why: page parts still sit in the opened card.
An htmx swap makes every node new, so their scroll and typed text would reset (`dashboard/ui/inplace/inplace.js`).
Then (2026-11-14): nine parts. Part 4 is cut in four. They are the fold's rows, what a finding and a comment open to,
what the other rows open to, and the Review row. The fold's own folds are kept in `memory` too, as
`fold.mine.<repo>#<n> <part>`. A finding's fix fold is kept the same way, as `fix <head> <id>`. A fix closed on one
review's head does not close the next review's. So are a failing check's reading (`found <head> <name>`), a handed
change's files (`hand <id>`) and a rebase's details (`rebase <head>`). So are the Review row's folds: the row itself
(`review`), what the head fixed (`fixed <head>`, so a new head starts folded), the Settled fold (`settled`), each of its
rows (`settled <id>`) and a settled finding's replies (`replies <id>`). Why: the fold's rows alone take the ready
check, the items, their owners and their clocks over from the page.
Then (2026-11-20): the htmx move stops at My PRs part 7. The window is drawn with egui ("The desktop app is a Swift
app today and moves to a Tauri window", Then of 2026-11-20), so no card moves to htmx any more. The three htmx items
are dropped. The state work stays, because `prw` works out each card's state (`crates/features/cards`) and egui draws
that same state. A web page for the phone is set aside for later, since on 2026-11-20 the maintainer was unsure they needed it. Why: the maintainer approved egui on 2026-11-20.

Retired (2026-12-22): the htmx pages; the move stopped on 2026-11-20 for the egui window. That the backend works out each card's state and the window draws it stands in "The window owns what is open; the data code owns the data".
