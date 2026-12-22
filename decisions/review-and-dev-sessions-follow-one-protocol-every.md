---
name: review-and-dev-sessions-follow-one-protocol-every
date: 2026-10-08
section: product
state: in force
---

# Review and dev sessions follow one protocol: every message gets an answer or turns red, and every open item has an owner.

Messages go to a session's own socket. That is the messenger's SendMessage to `uds:<socket>` of the
newest process of the session id (core/messenger.py). It never goes to a name ListAgents may not show. PR Watch
never writes to the socket itself. Of two processes of one id (a resumed session, its old window still open), the
one updated last is the session. Its name is the one kept and shown. Its socket is the one told (the
maintainer's #74, 2026-10-08 when the old window's name hid the renamed session, and nothing reached it). A session
with no process left is not sent to: "the session is gone", and the card says "<name> no longer runs, so it was not
told". Every message says how to claim and how to answer: `pr-watch-ctl.sh ack <repo> <pr>` (taking it),
`not-mine <repo> <pr> "<why>"` or a reply (bin/answers.py). Only the session told, or the ticket's own, may answer.
An item open now (a finding not marked, a check still failing) may be told and not answered any of those ways. It
gets one reminder at 10 min. With the PR's Auto-fix on, PR Watch's own session takes the PR instead ("Auto-push
needs no dev session"). At 20 min it turns red on the card, "Stuck 22 min: API-12 has not answered · nudged at 15:02
· switch the session below". For a check it says "above". It shows only while another session runs, on the Mac. The
card has Open its window for a session PR Watch started, and one notification goes out by the app's rule
(bin/answerclock.py). A stuck item has no session menu of its own. The session's name on the Session line is the one
place to switch. A switch there sends the items stuck to the session picked at once.
Each item gets its reminder and its notification once per telling; an answer brings none back. The same clock
runs for the review: your session's question it has not answered. Not mine puts the session's words on its items
in amber, with a select and "Send these 3 there" under the first; nothing more goes to that session. Nobody on
the ticket: "2 findings wait for a session ▾", each open item "Waits for a session", a select, "Give #90 to it" and
"Start a new one" (only then) under the first. There is also a note with the claim command. Under every open finding
and failing check its owner (bin/owners.py): "Sent to API-12 at 14:52", "API-12 is on it · 3 min", "Waits for a
session". A reply names the session that ran the command, never the one told. Values from the mockup's CSS
(ui/owner/, ui/telling/). The page grows by about 13 KB for it (the owner part and its gallery states, the who row,
the tour's words). tests/architecture.json's dashboard_bytes raised.
Why: on 2026-10-08, seeing red and yellow cards with nobody fixing them, the maintainer wanted a robust session protocol. They approved the mockup with its 10 min nudge and 20 min red timer.
An ack or not-mine with no id, or "all", takes only what is open now. What is open now is owners.open_now(), and the
teammates' comments told that wait for the session's word. A finding fixed or settled keeps its answer and time. A
not-mine with nothing open still refuses the PR, on every known id. A comment told is an id the session may name, by
its label (`c14701`). Its answer shows under it as its owner line, "API-12 is on it", or not mine with its why, with
none of the card's moves. The page grows by 434 bytes for it, and dashboard_bytes is raised by that alone.
Why: the maintainer (2026-10-09), on a PR whose session was told a teammate's comment and acked with no id. The ack
named two findings fixed an hour before, never the comment, and the card looked stuck; on 2026-10-09, the maintainer approved queuing the ack fix.
Why one place to switch, storage #195 showed four Send to another session menus beside the Session line's own. On 2026-10-10, the maintainer questioned keeping the extra dropdown and approved dropping it.
Then (2026-10-12) the session's name shows the dropdowns' drawn ⌄ after it, never a ▾. Every menu has the
same one (mockups/carets, column A).
Then (2026-12-18, the dev chat added this) a stuck line no longer says "switch the session above" or "below". The Not ready
row has had no session list since 2026-11-09, and the window has no switch press.
Then (2026-12-22): the card's words "no longer runs, so it was not told" went with the messenger. A session that ended
no longer holds the PR, and its open items wait for a session. PR Watch starts one by itself or offers "Start a fix
session". "Says not mine" went too. A session's not mine settles its item, so nobody is left to own it. A review never
owns an item, so it never turns red. The finding then says "waiting for the review's answer since" and the time. A stuck
item is always a session's.
