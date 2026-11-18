---
name: a-step-whose-session-works-breathes-one-that-waits
date: 2026-10-22
section: how-we-build
state: in force
---

# A step whose session works breathes; one that waits on a person is still (2026-10-22).

On a My PRs card's step
bar (`ui/minestrip/`) the step whose session is busy is "active". Its dot breathes, the line after it drifts, and
one muted line under its fact says what the session does ("running tests · 2 min"). Busy is Claude Code saying
working, or a run of its log going (`bin/sessionlive.py`). The words are read by code from the session's open tool
call and runs (`bin/devsession/sessiondoing.py`, a table, no tool named), never asked of the model. A step that
waits on a
teammate (an approval, changes asked) is a still hollow blue dot; yours stays the filled amber dot. Reduced motion.
Nothing moves, the clocks still tick. The "on it" clocks tick from the page's one 1 s loop (`ownerUi.tick()`),
never by a redraw. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: "I don't see anything moving, is it
doing anything?".
Then (2026-10-26): under the stepper one live line at the title column shows what the working step's session does
now (pictures `~/.pr-watch-dev/mockups/step-opens-terminal/live.png`, `live-hover.png`, `open.png`). The line has a blue dot that
breathes as the step does (no spinner; still under reduced motion). It shows the newest action's own words and how
long ago ("Running the orders tests · 40 s", the newest tool call's `description` from the session's log, else
`bin/devsession/sessiondoing.py`'s words). Under it, faint, is the session's newest sentence cut at one line
with "…", shown only when it adds something to the first row. Read by code from the log, never asked of the model.
The line and the step's blue words both open that session's terminal in the page (the `openTerminal` sheet;
tooltips "Open its terminal" and "Watch it work; closing leaves it running"). This works only on the Mac's own page.
On the phone they are plain words. No session working, or a step waiting on a person, gets no line and no link.
Why: the maintainer, on orders #162's card: "is it possible to click on the blue text for example and open the tmux
window session that's working on it", then "the only thing that moves now is the time; would be nice to see that
this card is doing anything right now like under the stepper the last thoughts or actions that the session is
doing"; picked "Action + last sentence" and "Line and step words".
