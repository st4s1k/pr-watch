---
name: a-cards-map-opens-where-it-is-a-state-waits-in
date: 2026-10-21
section: how-we-build
state: in force
---

# A card's Map opens "Where it is": a state waits in amber and runs in blue, by one function.

"Map ›" sits at the
top right of an opened My PRs card's steps and opens a popup from `GET /api/map` (`dashboard/ui/statemap/`). The popup
has the ticket · repo head (a plain menu for a ticket's other PRs) and one line (done · now · to go). Then come Done,
Now and To go. A tap on a row opens its when, by and why. `#my-prs/<repo>/<n>/map` opens it once. It opens over the
page in the What it did frame (the page's `.modal` and `.sheet`, one layer, the page under it inert and still). Now
and the card's Merge step take their colour from `mineStrip.tone()`. They are amber while it waits (on you, on
GitHub, on a teammate, on an Auto switch that is off). They are blue only while a session or the app works on it.
Blue is otherwise for links and folds. The map says a state runs only when its owner is a session or the app and its
Auto switch is on. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: yes to `mockups/statemap/statemap.png`,
with a waiting "now" and the Merge step amber (amber = Not ready), never blue.
Then (2026-10-22) a teammate's PR you review gets its own map, with Map › on its opened card and on its one-line row
in Quiet. The list is by state, each state once with its count, its rounds under it. Queued (the app moves it) and
Your turn (you move it) are two boxes in one frame, "Waits for a review". A Comments-only review with nothing open has
its own box in Quiet. The states and moves are `dev/specs/review-states.md`'s table, drawn by `core/statedraw.py`,
checked by `core/statecheck.py`; the history comes from the logs and GitHub, nothing new kept. Every map's popup
fills the window with the same gap on all four sides (40 px), no fixed width or height. The diagram fills its pane
and zooms (2026-10-24, "Stages: the diagram fills its pane and zooms"). Why: the maintainer, 2026-10-23: "how about
leaving left and right same gaps as below and above"; the mockups
`~/.pr-watch-dev/mockups/review-map/` (review-map.png, width-ab.png). The maintainer: "by state", "two boxes", "B but adaptive,
not hard set", "Map › on Quiet rows: yes". The table is `bin/reviews/reviewstates.py` (`REVIEWED`), its history
`reviewfacts.py` and `reviewmap.py` (`GET /api/map/review`, `/api/map/review/diagram`); Now is always the card's band.
