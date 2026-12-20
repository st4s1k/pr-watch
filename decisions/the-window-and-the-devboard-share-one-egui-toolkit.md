---
name: the-window-and-the-devboard-share-one-egui-toolkit
date: 2026-11-21
section: product
state: in force
---

# The window and the devboard share one egui toolkit, and its UI kit pane shows every part in five states (2026-11-21).

The toolkit is one crate, `crates/ui` (package `prw-ui`). It holds the theme, the dense row, the buttons, the pills, the
other parts, and the Usage drawing (week chart, week line, pace). The new window (`crates/window`) and the devboard
(`dev/board-window`) both draw with it. No colour or size has a second home, and one rule test checks all three crates.
A control that a second place needs moves into the toolkit first, and both places draw that part.
The toolkit knows nothing of PR Watch's state. It takes what it draws as arguments, so the devboard imports no PR Watch
module.
The UI kit is a pane of the new window. It lists every part by kind, with a page per part. The page says what the part
is, what it is made of, where it is used and what its settings are. It draws the part in five states. They are normal,
hover, disabled, busy and error.
Fields beside each state change the part's settings live, and nothing is saved. A state a part cannot have gives a
reason, "None. <why>". A new part is not done without its states shown, and a test fails when a part gives none.
The app's own Usage pane draws with the toolkit's Usage parts, and so does the developer edition's second Usage pane
(DECISIONS "The developer edition").
The web `/ui-kit` and `dashboard/` stay until part 15 of the egui window item deletes them.
Why: the web UI kit lives in `dashboard/`, which part 15 deletes, and nothing replaced it. On 2026-11-13, the maintainer asked for an interactive kit to test how each element behaves. One toolkit keeps the window's parts and the devboard's from drifting apart. On 2026-11-21, the maintainer accepted our picks on every question. It is part 1 of the queue item "The window moves to egui", which folds in the web wiki item of 2026-11-19.
On 2026-12-09 the devboard drew its Session button in five files and its Log button in three. A click on the Session
button left its tip open, while a click on other buttons hides it. The maintainer asked why it was not one shared part.
