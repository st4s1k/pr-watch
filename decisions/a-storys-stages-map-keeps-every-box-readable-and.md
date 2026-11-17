---
name: a-storys-stages-map-keeps-every-box-readable-and
date: 2026-10-30
section: how-we-build
state: in force
---

# A story's Stages map keeps every box readable and highlights the boxes that hold a subtask (2026-10-30).

In the
htmx move, a story's map shows every box readable, with nothing faint. The boxes that hold a subtask are highlighted,
with their keys under them. The story map's legend drops "✓ done" and "faint: not on its way", which do not apply
there. It says that a key under a box means that subtask is there now. A PR's map keeps its done, now and to-go
marks. Today's page is not changed. The old page goes at the switch. So this look is built in the htmx card after the
switch ("The page moves to htmx, card by card"). It is fixed live on the real page ("The Rust move is ripped off like
a bandaid"). Today `mapLit.place` (`dashboard/ui/statemap/maplit.js`) lights nothing on a story's map and fades every
box without a subtask. Why: the maintainer, 2026-10-30: "we could highlight one stage but not fade out the others, so
that the user can clearly read what the steps are", then quiz "In the htmx move (Recommended)".
