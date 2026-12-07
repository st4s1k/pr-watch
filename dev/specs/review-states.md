# A teammate's PR you review: every state, every event, one answer

The "Where it is" map for others' PRs. It replaces the gaps of the draft in `~/.pr-watch-dev/mockups/review-map/states.md`
(and `reviewstates.py`). Read against origin/main at b21c54c5: the band code is the same there as on this checkout.

Today no table keeps this. The band is worked out again at every read, from facts, by one function:
`turn_of()` in `dashboard/server.py:612-631`. So "today's code" below means: what that function and the facts it
reads give after each event. Built on the state machine of b21c54c5: Reviewing now is the `review` table's
`running` for the PR's head (`bin/reviews/passstates.py:23-28`, key `<repo>#<n>@<head>`); a pass's result is that
table's `ended` plus the PR's mark; Stop, time limit and a dead session are its `stopped`.

## The states

| State | Owner (moves it on) | Band today | Band (settled 2026-10-22) | Time limit, what it expects |
|---|---|---|---|---|
| Draft | the author: marks it ready | Quiet ("Draft") | same | none |
| Queued | the app: a free worker in the working hours | Your turn (no band of its own) | **Queued**, its own band | `auto_review.max_wait` (15 min), then it goes first; expects `review running` |
| Your turn | you: Review now | Your turn | same | none |
| Reviewing now | the review session | Reviewing now | same | the time limit per pass, then one more try |
| Ready for your approval | you: Approve | Ready for your approval | same | none |
| Author's turn | the author: push, reply, resolve | Author's turn | same | none |
| Approved | the author: merge | Quiet ("Approved") | same | none |
| Quiet by hand | you: Back to Your turn (a push or comment does not) | not built | Quiet ("Held by you"), until moved back, merged or closed; no review, no reminder | none |
| Not reviewed | you: a rule, or Review now | Not reviewed | same; also a new PR in a repo with auto review off, until Review now (2026-12-06) | none |
| Merged | end | Merged today (for `merged_keep`) | same | end |
| Closed | end | gone from the page | same | end |

Queued and Your turn are two states (the maintainer, 2026-10-22). Queued: Auto review takes the PR (its switch, its
rules, its size, the daily limit say yes; `bin/autohandled.py:33-37`). Your turn: they say no (Auto review off, Only
when you ask, over the size, the daily limit reached, a repo's first look). Outside the working hours a PR Auto review
takes is Queued ("starts at 09:00"), not Your turn. A Review now that waits for a worker is Queued too, from any
band (Ready, Author's turn, Approved): the band follows the PR's entry in the review queue
(`<state_dir>/background/queue.json`), one source.

Two words used in the table:

- **Due**: Queued when Auto review takes the PR, else Your turn.
- **Settled**: the first that holds: the author owes something (a failing check, a conflict, Stale main red, an open
  change request, an open comment of yours) → Author's turn; GitHub says approved → Approved; the last pass left the
  approval to you at this head (Full review) → Ready for your approval; the last pass at this head was Comments only
  and left nothing open → Quiet ("Reviewed · comments only · nothing open"); else → Author's turn. Stale main red wins over Ready, even when the pass left the approval to you (`Turn::word`,
  2026-11-19).
  Code: `server.py:625-631`. The Comments-only Quiet card answers every event as Approved does, except 8 (→ Approved).

## The events (28)

| # | Event | Sent by |
|---|---|---|
| 1 | pushes | author |
| 2 | replies, or resolves a thread | author |
| 3 | converts to draft | author |
| 4 | marks ready for review | author |
| 5 | merged (by hand or auto-merge) | author, GitHub |
| 6 | closed | author |
| 7 | comments or replies (a bot too) | teammate |
| 8 | approves with no text | teammate |
| 9 | requests changes | teammate |
| 10 | a check fails | GitHub |
| 11 | a conflict | GitHub |
| 12 | main moved (the repo's Stale main check turns red; a repo with no such check: nothing happens) | GitHub |
| 13 | cleared: checks green, conflict gone, Stale main green again | GitHub |
| 14 | a worker is free in the working hours | app |
| 15 | Review now | you |
| 16 | the pass approves (Full review, Approve by itself on) | session |
| 17 | the pass finds nothing open, leaves the approval to you (Full review) | session |
| 18 | the pass leaves findings or comments open | session |
| 19 | the pass finds nothing open, Comments only | session |
| 20 | you Stop the pass, or its session died | you, app |
| 21 | the pass runs over its time limit | app |
| 22 | Approve (or Approve again) on the card | you |
| 23 | a rule makes it Not reviewed | you |
| 24 | a rule lifts Not reviewed | you |
| 25 | Auto review goes off for it (switch, rule, size, daily limit) | you, app |
| 26 | Auto review comes on for it (switch, rule, limit lifted) | you, app |
| 27 | the working hours end | clock |
| 28 | the working hours start | clock |

A teammate's approval with text is two events at once (7 and 8): see the priority below.

## When two land together

Highest first. The same order `turn_of()` uses, so the code agrees (5 is new, settled 2026-10-22):

1. Merged, Closed (the card leaves the open list).
2. Not reviewed (a rule) (`server.py:617`).
3. Reviewing now: a running pass holds the card; what lands during it is applied at its end, before its result
   (`server.py:619`).
4. Draft (`server.py:623`; drafts never get news: `bin/watch-prs.py:264`).
5. Queued: the PR has an entry in the review queue (Auto review took it, or a Review now waits for a worker).
6. Something new → Due: a push, a reply, a resolved thread, a teammate's comment or change request (`server.py:621`).
7. Settled: author owes → Approved → Ready → Quiet (Comments only, nothing open) → Author's turn
   (`server.py:625-631`).

So a teammate who approves and comments in one go: the comment is new → Due → the recheck → Approved when it finds
nothing open (pricing #127, Oct 22, 11:35–11:37).

## The table: every state × every event

"stays" means no move. Code refs used below:
- **turn**: `dashboard/server.py:612-631` (turn_of)
- **news**: `bin/watch-prs.py:247-265` (what is new since the last pass; drafts and Not reviewed get none)
- **fresh**: `bin/pr-watchd.py:185,211` (only a new line is put in the queue)
- **mark**: `bin/watch-prs.py:336` (the mark's time is the pass's end) and `bin/reviews/passmark.py:60,63`
- **pick**: `bin/reviews/startpick.py:135` (a closed or draft PR leaves the queue when picked)

### Draft

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 8, 9 | stays | agrees: news (drafts get no news) |
| 3 | stays | agrees |
| 4 | Due if its head was never reviewed or something is new since the last pass; else Settled | agrees: news, turn |
| 5 | Merged (GitHub refuses a draft's merge) | n/a |
| 6 | Closed | agrees: only open PRs are read (`bin/cardread.py:269`) |
| 10–13 | stays | agrees: turn (Draft before the checks) |
| 14 | stays | agrees: pick |
| 15 | stays (refused: "a draft: no review") | agrees: `bin/background.py:630` |
| 16–21 | stays (no pass) | agrees |
| 22 | stays (no Approve) | agrees: `dashboard/approvepress.py:29` |
| 23 | Not reviewed | agrees: `server.py:617` |
| 24–28 | stays | agrees |

### Queued

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 8, 9 | stays (the pass reads the newest head) | agrees: turn 621, fresh keeps its entry |
| 3 | Draft | agrees: news, pick |
| 4 | stays | n/a |
| 5 | Merged | agrees: pick, `server.py:832` |
| 6 | Closed | agrees: pick |
| 10–13 | stays (the review never waits for CI) | agrees: turn 621 |
| 14 | Reviewing now | agrees: `bin/reviews/startstep.py`, `server.py:607-610` |
| 15 | to the front: Reviewing now if a worker is free, else stays (first) | agrees: `bin/background.py:598-630` |
| 16–21 | stays (no pass) | agrees |
| 22 | stays (no ready mark at this head) | agrees: `approvepress.py:29` |
| 23 | Not reviewed | agrees: turn 617, start-pass refuses (`watch-prs.py:601`) |
| 24 | stays | n/a |
| 25 | Your turn | agrees: `bin/reviews/switchoff.py:29`, fresh 211 |
| 26 | stays | agrees |
| 27, 28 | stays ("starts at 09:00"; event 14 moves it) | agrees: `startstep.py:148` |

Band: today Queued shows under Your turn (`server.py:621`, `dashboard/ui/bandfold/bandfold.js:23`), told apart only
by the card's line ("review: auto", "Queued · 2nd"). Settled 2026-10-22: its own band, Queued.

### Your turn

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 8, 9 | stays | agrees: turn 621 |
| 3 | Draft | agrees: news |
| 4 | stays | n/a |
| 5, 6 | Merged, Closed | agrees |
| 10–13 | stays | agrees: turn 621 |
| 14 | stays (the app does not take it) | agrees: fresh 211 |
| 15 | Reviewing now if a worker is free, else Queued | agrees (today both show under Your turn; settled: Queued has its own band) |
| 16–21 | stays | agrees |
| 22 | stays | agrees |
| 23 | Not reviewed | agrees: turn 617 |
| 24, 25 | stays | agrees |
| 26 | Queued, at once (settled 2026-10-22) | **differs**: only a new line is queued (fresh 185, 211). A PR held by the daily limit at 15:00 still waits in Your turn the next morning, until its next push or comment. |
| 27, 28 | stays | agrees |

### Reviewing now

What lands during the pass is applied at its end, before the pass's result (priority 5 above 6).

| # | Next | Today's code |
|---|---|---|
| 1 | stays; at the end → Due (the pass read the old head) | agrees: the mark keeps the head the pass read (`watch-prs.py:320-336`) |
| 2 | stays; at the end → Due | **differs** (the bug below): the mark's time is the pass's end, news only after it (mark, `bin/resolvedby.py:10`): a reply or resolve during the pass is lost |
| 3 | stays; at the end → Draft | agrees: turn 619 before 623 |
| 4 | stays | n/a |
| 5, 6 | Merged, Closed (the pass ends: not open) | agrees: `watch-prs.py:591, 906` |
| 7 | stays; at the end → Due | **differs**: mark (`passmark.py:60`). Victor comments at 11:36 in an 11:35–11:37 recheck that already read the thread: never rechecked, the card goes to Approved. |
| 8 | stays; Settled counts it at the end | agrees |
| 9 | stays; at the end → Due | **differs**: mark (`passmark.py:63`): not news; the card goes to Author's turn by the change request, with no recheck |
| 10–13 | stays; Settled counts them at the end | agrees: turn 619 |
| 14 | stays | agrees |
| 15 | stays (no Review now while one runs) | agrees |
| 16 | Approved | agrees: turn 627 |
| 17 | Ready for your approval; Approved when a teammate already approved | agrees: `server.py:722`, turn 627-629 |
| 18 | Author's turn | agrees: turn 625-626 |
| 19 | Approved when GitHub says approved, else Quiet ("Reviewed · comments only · nothing open"; settled 2026-10-22) | **differs**: turn 631 gives Author's turn, "Nothing new since your last look", though the author owes nothing |
| 20 | Your turn | agrees: no mark, so the news stays; not queued again (fresh 185) |
| 21 | Queued (one more try); after that try, Your turn | agrees: `bin/reviews/turn.py:115` |
| 22 | stays (refused while a review runs) | agrees: `approvepress.py:44` |
| 23 | Not reviewed (the pass runs on, folded) | agrees: turn 617 |
| 24 | stays | n/a |
| 25, 26 | stays (a running pass is left alone) | agrees: `switchoff.py:1-4` |
| 27, 28 | stays (the hours pace only starts) | agrees: `startstep.py:148` |

### Ready for your approval

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 9 | Due | agrees: news, the ready mark holds only at its head (`server.py:722`) |
| 3 | Draft | agrees |
| 4 | stays | n/a |
| 5, 6 | Merged, Closed | agrees |
| 8 | Approved | agrees: turn 627 before 629 |
| 10, 11 | Author's turn | **differs**: `Turn::word` keeps Ready at an offered head; only a red Stale main (12) moves it |
| 12 | Author's turn | agrees: Turn::word (red Stale main is never Ready) |
| 13 | stays | agrees |
| 14 | stays | agrees |
| 15 | Reviewing now if a worker is free, else Queued | **differs**: while it waits in the queue the card stays under Ready (turn_of never reads the queue entry) |
| 16–21 | stays | agrees |
| 22 | Approved | agrees: `approvepress.py:58`, `server.py:728` |
| 23 | Not reviewed | agrees |
| 24–28 | stays | agrees |

### Author's turn

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 9 | Due | agrees: news, turn 621 |
| 3 | Draft | agrees |
| 4 | stays | n/a |
| 5, 6 | Merged, Closed | agrees |
| 8 | Settled (Approved unless the author still owes something) | agrees: turn 625-627 |
| 10, 11, 12 | stays | agrees |
| 13 | Settled: Ready again with no new pass when the last one offered this head | agrees |
| 14 | stays | agrees |
| 15 | Reviewing now if a worker is free, else Queued | **differs**: stays under Author's turn while queued |
| 16–21 | stays | agrees |
| 22 | Approve again: stays while your comments are open, else Approved | agrees: turn 625-627 |
| 23 | Not reviewed | agrees |
| 24–28 | stays | agrees |

### Approved

| # | Next | Today's code |
|---|---|---|
| 1, 2, 7, 9 | Due | agrees: news, turn 621 (pricing #127) |
| 3 | Draft | agrees |
| 4 | stays | n/a |
| 5 | Merged | agrees |
| 6 | Closed | agrees |
| 8 | stays | agrees |
| 10, 11, 12 | Author's turn | agrees: turn 625-627 |
| 13 | stays | agrees |
| 14 | stays | agrees |
| 15 | Reviewing now if a worker is free, else Queued | **differs**: stays in Quiet while queued |
| 16–21 | stays | agrees |
| 22 | stays (no Approve offered) | agrees |
| 23 | Not reviewed | agrees |
| 24–28 | stays | agrees |

### Not reviewed

| # | Next | Today's code |
|---|---|---|
| 1–4, 7–13 | stays (no news, no pass by itself) | agrees: news 264-265, turn 617 |
| 5, 6 | Merged, Closed | agrees |
| 14 | stays | agrees: start-pass refuses (`watch-prs.py:601`) |
| 15 | stays: a Comments-only pass runs inside it, the card folded | agrees: `server.py:617, 666`; DECISIONS "Settings resolve per repo and author" (2026-10-15) |
| 16–21 | stays (that pass ends) | agrees |
| 22 | stays (Comments only: no approval) | agrees: `approvepress.py:42` |
| 23 | stays | n/a |
| 24 | Draft if a draft; Due if its head was never reviewed or something is new since the last pass; else Settled | agrees: news, turn |
| 25–28 | stays | agrees |

### Merged, Closed

Every event: stays (end).

### A new PR

Opened: Not reviewed when a rule says so, or when the repo's auto review is off and no rule takes the PR (it leaves at
its first pass, Review now); else Due. Opened as a draft: Draft (Not reviewed first). A repo's first
look: Your turn, nothing starts by itself until its next push (`bin/autohandled.py:13-27`, `pr-watchd.py:189-190`).
All agree.

## Count

- 224 cells for the 8 open states (8 × 28), plus 56 for the 2 end states (all stay): 280.
- Today's code differs in 8 cells: Your turn × 26; Reviewing now × 2, 7, 9, 19; Ready, Author's turn, Approved × 15.
- One band differs: Queued has no band; it shows under Your turn.
- The draft table (`states.md`) also has two moves the code rightly lacks: Draft → Your turn always (code: only when
  something is new, DECISIONS "A pass never starts for a head already reviewed"), and Author's turn → Approved on any
  approval (code: only when the author owes nothing).

## Checks

`bin/core/statecheck.py` checks only the drawing (boxes, arrows, words). A `Row` has no event, so "every state ×
event has one answer" has no place there. It needs an event per row (or an events table beside the rows) first.

## Settled (the maintainer, 2026-10-22: "yes" to each of the three questions)

1. A Comments-only pass that leaves nothing open, with no approval (Reviewing now × 19), goes to Quiet, not Author's
   turn: the author owes nothing. Its line: "Reviewed · comments only · nothing open".
2. Queued is its own band, apart from Your turn. Queued: the app moves it on (a free worker, the working hours). Your
   turn: you move it on (Review now, or Auto review back on). A Review now that waits in a full queue, from Ready,
   Author's turn or Approved, moves its card to Queued.
3. When Auto review comes back on for a PR (its switch, a rule, the daily limit lifted or raised), the PRs it now takes
   that wait in Your turn are queued at once, not at their next push or comment (Your turn × 26). A PR whose pass you
   stopped, or that ran out of time twice, stays in Your turn: it was taken once already.

The bug the table found (Reviewing now × 2, 7, 9): a reply, a resolve, a teammate's comment or change request that
lands while a pass runs is lost, because the mark's time is the pass's end (`bin/watch-prs.py:336`,
`bin/reviews/passmark.py:60,63`, `bin/resolvedby.py`). It must get a recheck.

Queued (dev/inbox, 2026-10-22):

- Bugs: "What a teammate writes while a review runs gets a recheck, never lost." *(S · bug)*
- Queue: "Queued is its own band, and a Comments-only review with nothing open goes to Quiet." *(M · feature)*
  (answers 1 and 2: both in `turn_of()` and the bands).
- Queue: "When Auto review comes back on, the PRs it now takes that wait in Your turn are queued at once."
  *(M · behaviour)* (answer 3: the watcher).
