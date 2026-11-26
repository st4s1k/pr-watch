---
name: a-sessions-terminal-is-your-own-prw-attach-the
date: 2026-10-27
section: product
state: in force
---

# A session's terminal is your own (`prw attach`); the page only watches it, as HTML, also from the phone.

Never
through the phone's address; every terminal request needs the token and the page's own Origin; the page names the PR,
never the session. Esc and Tab in the terminal are the session's. Closing it detaches: the session goes on.
Was: A review session's terminal opens only in the page on the Mac itself.
Why: typing into the session can run anything its allowed list lets it run; the queue item asked for "localhost
only, token required, Origin checked on every terminal request". Claude Code uses Esc to interrupt.
Then (2026-10-27) viewing is not typing. Any session PR Watch runs in its tmux can be watched view-only, also
from the phone. No keys are sent. A snapshot comes every 2 s while open. Every session mention in the page is one
link part (`ui/sessionlink/`, given the session id). It opens one viewer in the side column, where the chat opens
(look A of `~/.pr-watch-dev/mockups/session-view/`). On the phone it is a bottom sheet. An ended session shows its last screen,
greyed. On a card row a click on the name opens the screen. The row's menu moves to a small ⌄ beside it.
Typing stays in Open terminal, on the Mac only. Why: the maintainer, "I want to be able to click on any session
mention and open a tmux view in UI view-only", "a generalized component … single point of truth"; picked A
after the argument (rows and screen side by side), "Yes, view-only on the phone".
Then (2026-10-29): typing moves to your own terminal (`prw attach`), and the viewer shows the screen as HTML
("Sessions run in `prw host` and open in your own terminal").
Then (2026-11-08): the viewer opens in a big dialog, not the side column (the maintainer, 2026-11-08 13:12: "a pop-up
window for readonly session view would be better than showing it in the sidebar, kinda crammed in there"). It is
about 80% of the window's width and height, with the page dimmed behind it. ×, Esc and a press on the dim area close
it. Focus goes back to the link. Under 820 px it stays the bottom sheet. The side column and the ticket chat stay;
they no longer close each other. Was: the viewer took the side column's place, look A.
Then (2026-11-23): in the egui window, Open terminal shows the session's screen in the Sessions pane, view only. A click
on a session's name does the same. It stands on a started ticket's card, on a ticket's row while your own session runs and
on a running review. The window has no typing terminal. Typing stays in your own terminal (`prw attach`). Why: part 23 of the
move to egui. The window reads state through `prw serve`, and the rule above keeps typing out of anything PR Watch draws.
Then (2026-11-25, the dev chat added it): viewing may size the session. While the dialog is open, the session's terminal
takes the dialog's columns and rows (`POST /api/sessions/size`). So Claude Code draws at that width. The old size comes back
when the dialog closes. Still no key is sent. Why: the screen took the session's own 80 columns, about half of the dialog.
Then (2026-11-26): the dialog may type, behind a toggle. "Allow input" sits in the dialog's footer. It is off each time the
dialog opens. While it is on, the keys typed in the dialog go to the session, Esc and Tab too. It works only in the window on
the Mac, never from the phone. Every key request needs the token and the window's own Origin, as every POST does. Turning
it on opens a pop-up that asks first. It says why this is a bad idea. A key can approve a tool, answer a question or stop
the review. Esc interrupts the session. A key sent by mistake changes the PR's review. Your own terminal (`prw attach`) is
the safe way. Its buttons are "Allow input" and "Cancel", and Cancel leaves the toggle off. The footer says "Keys are sent"
while it is on. Why: the maintainer, 2026-11-26 12:55, "fix it now and add a toggle to allow input", then "with a
disclaimer why this is a bad idea" and "pop-up confirmation". Was: no key is ever sent.
