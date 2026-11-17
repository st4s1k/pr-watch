---
name: every-session-pr-watch-starts-is-kept-4-weeks-live
date: 2026-10-06
section: product
state: in force
---

# Every session PR Watch starts is kept 4 weeks, live or ended; a rogue one is red with End it.

Each start and end
of a review pass, private review or recheck, conflict pass and reopened session is logged in
`<state_dir>/sessions.log` (bin/reviews/history.py). A session answering your session is logged too. Each line says
why it ended ("finished: 2 findings", "Stop from the dashboard", "time limit", "died: exit 1", "replaced by a newer
review"). A start in a window that still has one ends the older ("replaced"), and each check ends one no record holds.
The Sessions sheet, beside Activity (dashboard/sessionsheet.py, `ui/sessions/`), shows them live first. Each row has
the state now, the actions and the units of usage. They come from the session's own file (core/sessionfile.py, the
maintainer's usage meter's weights). It also has the card's own buttons. Its link and the panel's Sessions row count
the live ones, red with the rogue ones. Rogue (bin/rogue.py) is a window on PR Watch's tmux server or a Claude process
of this install that no record holds. A Claude process has its hook in its own jobs folder. It is also a record whose
window is gone, or a window past its time limit and its time open for questions. One someone has open stays. One
warning in Errors once a check finds the same again (a window closing as a check looks is no warning). End it acts
only while it is still rogue, and never on the timer or the tmux server, which show as such. The look runs at each
check while background reviews are on or a session is held. A live row says its state. A gone window's row says "its
window is gone" once, as its rogue reason. The page grows 16 bytes for that: `dashboard_bytes` raised.
Why: the maintainer: "I want to keep track / log of all sessions, to see if there are any rogue ones active and which
ones have been closed and what was their job and so on".
