# Review and dev sessions follow one protocol

Source: WORK.md item "Review and dev sessions follow one protocol: a session claims its PR, every message gets an
answer or turns red, and every open item has an owner." Mockup: `mockups/session-protocol/session-protocol.png`
(4 states), "ok" from the maintainer on 2026-10-08.

## What changes

1. **Claim.** `pr-watch-ctl.sh claim <repo> <pr>` ties the PR's ticket to the session that runs the command.
   That session is found by its process: the first ancestor with `~/.claude/sessions/<pid>.json`, then the newest
   file of that session id. `unclaim` lets it go. A claim beats PR Watch's own pick and is never replaced by one.
   The card says "claimed #90 at 14:52" or "picked by PR Watch".
2. **Address by session.** The messenger sends with SendMessage to `uds:<socket>`. The socket comes from the newest
   running process of the session id. It never addresses a name. No process: the send fails with "the session is
   gone".
3. **Answer or escalate.** Every message names `ack`, `not-mine "<why>"` and `reply` (and `claim`). An item told and
   not answered:
   - after 10 min: one nudge (a message);
   - after 20 min: red "Stuck N min: X has not answered · nudged at hh:mm", Open its window (a window PR Watch
     started), Send to another session, and one notification.
   The same clock runs on the review's side: your session's question with no answer from the review.
4. **Not mine.** `not-mine` puts the session's words on its items in amber. Nothing more goes to the session that said no.
5. **Nobody claimed.** "No session has claimed #N". The first item: "Waits for a session". The row
   under the card shows only while something is open: "<name> holds it" while your own session holds the ticket, else
   "Start a fix session". A note gives the claim command. With Auto-fix on and no session for 10 min, PR Watch
   starts one (bin/devstart.py).
6. **An owner on every open item.** Findings and failing checks: "Sent to X at hh:mm", "X is on it · 3 min", "X says
   not mine", "Stuck …", "Waits for a session", "Judged flaky · PR Watch ran it again at 14:50 · running".
   A failing check of your PR goes to the session as a message (Auto-fix on). One judged flaky is re-run once per
   head (`gh run rerun <run> --failed`) instead.
7. **The real sender.** A reply shows the name of the session that ran the command.

## Where it lives

- `bin/caller.py`: the session that runs a command (ancestor walk, newest file).
- `bin/claims.py`: claim and unclaim.
- `bin/answers.py`: ack and not-mine.
- `bin/answerclock.py`: the 10 and 20 min clock, both sides.
- `bin/owners.py`: the owner line of each item for the card.
- `bin/checktell.py`: a failing check of your PR: re-run once when flaky, else told to the session.
- `bin/devsession/claimwait.py`: how long a ticket has had no session (Auto-fix waits 10 min).
- `dashboard/ui/owner/`: the owner line and its actions; `dashboard/ui/telling/`: the who row.

## Tests

`tests/test_sessionprotocol.py`: a claim ties by session id and beats the pick; a message goes to the newest
process's socket; nudge at 10 min, red and one notification at 20; not-mine shows its words and stops telling; no
claim: state 4, Auto-fix starts at 10 min; a flaky verdict re-runs the failed jobs once per head; a reply names the
session that ran it.
