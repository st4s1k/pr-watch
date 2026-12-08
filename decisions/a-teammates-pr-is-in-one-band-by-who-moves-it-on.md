---
name: a-teammates-pr-is-in-one-band-by-who-moves-it-on
date: 2026-10-22
section: how-we-build
state: in force
---

# A teammate's PR sits in the first section it matches, from Merged today to Not reviewed, and a tag names its state.

Queued is its own
band. The PR has an entry in the review queue (Auto review took it, or a Review now waits for a worker), from any
band. Your turn holds what only you move on (Review now, or Auto review back on). A Comments-only review that leaves
nothing open, with no approval, goes to Quiet ("Reviewed · comments only · nothing open"), not Author's turn. The
author owes nothing. Auto review comes back on for a PR (its switch, a rule, the daily limit lifted). Then the PRs it
now takes that wait in Your turn are queued at once, not at their next push or comment. What a teammate writes
while a pass runs (a reply, a resolve, a comment, a change request) gets a recheck, never lost. The table of every
state and event is `dev/specs/review-states.md`. Why: the state table found Queued shown under Your turn, and a
Comments-only card in Author's turn with nothing owed. It also found a PR held by the daily limit still waiting the
next morning, and comments lost during a pass (a teammate's PR, 2026-10-22). The maintainer, 2026-10-22: "yes" to
each of its
three questions.
Then (2026-10-22) the Queued band sits after Reviewing now and before Author's turn. Reviewing now, the band that
can need your answer, stays in one place whatever the queue's length. The queue reads top-down (running, next,
2nd). Why: in flow order (Queued first) Reviewing now slid 383 px down with 2 queued and 520 px with 6
(`~/.pr-watch-dev/mockups/review-bands/queued-place.png`). The maintainer, 2026-10-22: "ok" to B.
 Then (2026-11-09) a teammate's PR in Your turn, Ready or Author's turn can be moved to Quiet by hand. A link "Move to
 Quiet" beside Review now (`quiet-move` on `/api/action`) holds it (Held by you). It stays there until you bring it
 back or it is merged or closed. You bring it back with "Back to Your turn" in the ⋯ menu of its Quiet row, drawn with
 no session (`quiet-back`, which releases it). A push or a comment does not bring it back, it gets no review and no
reminder. Your own PR
 gets neither control. Why: the maintainer, 2026-11-09: "wanna be able to move this to quiet"; asked whether a push
 or comment brings it back: "No, only by hand".
Then (2026-11-12 11:39): the card of a PR you moved to Quiet says "Quiet by you", where it said "Held by you".
The rule is in "The state machines get typed edges first, then a PR type and a ticket type (2026-11-07)", its
Then of the same time.
Then (2026-11-17 00:21): there is no moving to Quiet by hand. Move to Quiet, Back to Your turn, "Quiet by you", the
`quiet-move` and `quiet-back` presses and the `held` state are removed. A PR held now goes back to the band it would
have without the hold. Quiet keeps what lands there by itself. That is a Comments-only review with nothing open, and
your PR whose base PR moved ("Base moved"). Why: on 2026-11-17 the maintainer said new PRs in repos with no auto
review already go to Not reviewed. So the button is not needed, and Quiet is for other things. Then: "ok then,
remove manual quiet".
This also ends the Held rule of 2026-11-12 11:39 in "The state machines get typed edges first".
Then (2026-12-06): Move to Quiet is back, and the Then of 2026-11-17 no longer holds. The move to egui brought the
link back on 2026-11-23 (dbec4080c). From 2026-11-18 to 2026-12-04 the maintainer moved 12 teammates' PRs to Quiet
by hand. None of them had a PR Watch review, and each one sat in Your turn with nothing for the maintainer to do. Why:
the maintainer, 2026-12-06, "had to move it to quiet cause they were in Your turn", then "gotta have a deterministic
set of conditions for each section in PR reviews". Topic review-bands writes those conditions.
Then (2026-12-06 22:17): a new PR that no auto review rule takes waits in Not reviewed until Review now. It never
lands in Your turn by itself. The Then of 2026-11-17 said so already. But the card read a repo with auto review off
at its own review level, so new PRs there still landed in Your turn. On 2026-12-07 architecture#43 became the 13th
PR moved to Quiet by hand for this. Why: the maintainer, 2026-12-06 22:17, "Not reviewed (Recommended)" on
[review-bands-1].
Then (2026-12-08 01:03): the sections follow where a PR is in your review, not who moves it on. A PR sits in the
first row it matches. 1 Merged today, merged within the keep time. 2 Draft, a draft on GitHub. 3 Approved, your last
own review is an approval. 4 Not reviewed by hand, a PR you moved there, until GitHub asks you again. 5 In review, a
PR Watch pass or a review by you exists. 6 Review requested, GitHub asks you or your team. 7 Not reviewed, every other
open PR. A new commit or a conflict does not bring back a PR you moved by hand. PR Watch's lock never counts as your
review. A tag on each card names its state. The tags are Queued, Reviewing, Asks you, Stopped, Changes asked, Ready
to approve, Nothing open, New commits, Asked again and Auto review. In review shows the cards that need you first,
and its header counts them. Your turn, Ready for your approval, Reviewing now, Queued, Author's turn and Quiet are no
longer sections. Move to Quiet becomes Move to Not reviewed. Why: the maintainer, 2026-12-06, asked for "a
deterministic set of conditions for each section". Then came "if a PR has already entered a review state flow, all
the states belong in one section". On 2026-12-08 the dev chat wrote that idea as this table. The maintainer answered
its one open question with "review-bands-7 your pick".
Then (2026-12-08): the tag Nothing open becomes All handled when the review's findings are all handled, and Nothing
found when the review found none. These are the words of My PRs. Why: one state has one word on every pane. The
maintainer chose "All handled" on 2026-12-08, topic second-ux-sweep.
Was: A teammate's PR is in one band by who moves it on. Queued is the app's, Your turn is yours, and you can move one
to Quiet by hand.
