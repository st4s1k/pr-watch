---
name: where-it-is-lights-the-prs-own-diagram-with-no
date: 2026-10-21
section: how-we-build
state: in force
---

# "Where it is" lights the PR's own diagram, with no second drawing.

`statedraw.svg(style=False)` gives the
picture without its own colours. `GET /api/map/diagram?part=pr` returns the PR's own part (`statelayout.VIEWS`, its
own part, scaled to fill the pane) with its class rules scoped under `.smap svg`
(`statedraw.scoped_rules`). `ui/statemap/maplit.js` only adds classes. Done boxes and taken arrows are green. The now
box is amber while it waits (blue while it runs). To-go is grey and dashed, and the rest is faint. `mapdiagram.css`
maps them to the theme's tokens. Under 560 px the picture sits in a fold. `dashboard_bytes` raised. Why: the
maintainer,
2026-10-21: yes to `mockups/statemap/statemap.png`, amber instead of blue for a waiting now.
Then (2026-10-22) a PR's map shows the PR's states only, with its own small diagram and list, no story's session and
no ticket's steps. It fits the popup without scrolling. Done also counts the steps the card shows
done before the kept states (one function, `mapRows.withCard`, read by the list and the diagram). A merged PR's Now is
Merged. The ticket has its own map, Map › on its My tickets card, with
the ticket's states only (Reading to Done). A story's map lists its subtasks, each with its state. Still one drawing.
Each map draws one table of the same picture code. Why: the whole picture opened scrolled into its middle, the PR's
way out of view. The maintainer: "why not show only PR states? also a ticket map can be with states for the
ticket, this way it is compact and not overwhelming", then "yes, fold and queue it". Built: `statemap.ticket` (GET
`/api/map?ticket=`), `statelayout.TICKET` and `ALONE` (its own place set, `?part=step`). Also built:
`ui/statemap/mapticket.js` (the ticket's and the story's panel), `maplist.js` (the list both maps share) and
`mapLit.place` (a story's keys on the boxes).
Then (2026-11-03): Rust draws the maps the old way. It ports the hand-placed table (`statelayout.py`), the
drawer and its checks to Rust. It keeps the same boxes, OPEN frame, bends and theme rules, and no label on a label.
A new
state is one line with its place. The grid in `crates/features/cards/src/diagram.rs` goes. A teammate's PR shows
the review pass's 4 states for now; the 10 state table waits until Rust keeps it. Why: the Rust switch drew a
grid with 129 arrows and a light style. Every box was faint and the labels piled up (topic stages-style). The
maintainer, 2026-11-03: "old way was really neat", "can we achieve it in rust? same style modern look", then
"yes, record C and queue it" (rust item rust-maps-old-look).
Then (2026-11-11): Rust draws a teammate's ten states again, and Now is the card's band. The table is
`crates/features/cards/src/reviewed.rs` (Draft, Queued, Your turn, Reviewing now, Ready for your approval, Author's
turn, Approved, Reviewed nothing open, Not reviewed, Merged, Closed). Its places are `picture/review_layout.rs`. Its
Now is `turn::stage`, the same function as the page's bands. Nothing new is kept. Done is walked from the kept pass
moves, the rounds are `rounds.rs`'s, under Reviewing now. The review's six steps stay on the card's stepper, not on
the map.
The frame "After a review" holds Ready, Author's turn, Approved and the box "Reviewed, nothing open"; both stay.
Why: the maintainer, 2026-11-11 00:45: "stages for other's reviews should be more detailed don't you think?", 00:47
"yes" to the three-line plan, 01:07 "an in review block like in my prs is enough", 01:43 "Yes, build it" to
`~/.pr-watch-dev/mockups/review-map-ten/review-map-ten.png`. Also "Keep both" to the frame and the box.
Then (2026-12-08): the box "Reviewed, nothing open" says the PR's own word, "Reviewed, all handled" or "Reviewed,
nothing found". Why: the tag and the box name one state with one word. The maintainer chose "All handled" on
2026-12-08, topic second-ux-sweep.
