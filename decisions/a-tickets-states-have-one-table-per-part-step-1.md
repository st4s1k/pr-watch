---
name: a-tickets-states-have-one-table-per-part-step-1
date: 2026-10-20
section: how-we-build
state: in force
---

# A ticket's states have one table per part; step 1 only logs what it would refuse.

The story's session and each
ticket's step have a table of moves (from, to, who may send it: `bin/core/statemachine.py`, `bin/tickets/states.py`).
Every move goes through one door that keeps a version and logs one line in `state-machine.log`. In step 1 the door
only logs: a move with no row is written as `would refuse` and kept anyway. Two parts that disagree about who owns a
PR's next step are one error in Errors (source `state machine`, `bin/ownerclash.py`), once per clash. The diagram in
`docs/how-it-works/ticket-states/` is an SVG like the spec's page, drawn from the tables and a table of places
(`bin/tickets/statelayout.py`). A test fails when it is not the one the tables draw. It also fails when a move has no
arrow, a state no place, or an arrow or words cross a box. No counts and no waiting week. What the log shows is read
as we go. In step 2 the table decides the session's step words and asks (`bin/tickets/door.py`). One with no row is
refused with one line (`<KEY> is in build: plan is not a step from there`), logged `refused` and kept nowhere. Start,
Build it, Stop, Resume and the answer carry the version of the ticket's states the page showed; an old one gets "This
ticket changed: reload". Every other move stays log-only.

Why: the maintainer, 2026-10-20: "I want a robust state machine", "I want this diagram in repo by the end with a
readme ... somewhere in docs"; then "a week is too long dude, this is not production code it's a pet project", "we can
analyze it as we use it"; and on the first drawing (Mermaid): "the mermaid diagram is ugly, but the diagram in
artifact is pretty, I want that one"; and for step 2, "step 2 right behind it: the table starts deciding".
Then (2026-10-27) a change asked in a chat is the event "change asked", sender "you via chat", through this door. The
app resumes the build session for Reworking ("A chat has its own session; it reads its card's sessions and messages
them only through PR Watch", 2026-10-27).
Then (2026-10-27): what shipped above as "Step 2" is the spec's step 3's first half; the spec's step 2 is dropped.
Step 3 is now only "the table decides the clicks". Start, Resume, Stop and Build it are each one move by you with the
page's version. They are written before they act, and refused with one line when the table has no row. Build it moves
Plan ready to Building; the answer is a message, checked for its version only. A ticket's session is kept under its
own key, a subtask's too. Reworking and "change asked" are step 5. The message door (`bin/reviews/tell.py`) is a
separate door, not tied to these steps. The maintainer: "step 3 = the table decides the clicks", "the subtask's own
key", "Build it moves the state; the answer doesn't", "step 5, as the spec says".
