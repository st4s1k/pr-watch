---
name: a-prs-state-is-kept-and-owned-facts-are-events
date: 2026-10-28
section: how-we-build
state: in force
---

# A PR's state is kept and owned; facts are events; every move with no row is refused (2026-10-28).

Like ownership
in Rust, a PR is in one state at a time, and that state owns it. Only the owner moves it, to one of the few next
states its table lists. When the owner's session ends, it reports done with its outcome. The table picks the next
state, whose owner the app starts, until an end state (Merged, Closed). The state is kept, not worked out again at
each check. What the check reads on GitHub and Jira is an event sent to the state that owns the PR. It can be merged,
closed, a new comment, behind main, a red check or a Jira status. The state takes it or keeps it for after its own
job. A rebase or a push is a job the owner asks for, never a takeover by another part. This replaces the spec's "the
PR itself ... worked out at each check, never kept" (dev/specs/state-machine.md, The parts, 1) and turns its step 4
(the check's repair) into "the check sends facts as events". The door refuses every move with no row, not only your
clicks, once the flow watch has gone 3 days with no "would refuse" line. A refused move parks the key with one line
and never skips ahead.

Why: the maintainer, 2026-10-28: "a PR can have only one state at a time, and that state/session holds the ownership
of the PR, after it finishes, it knows who to pass the ownership onto, next state that will start the next session, it
is a flow, not a random set of states ... the state machine should drive the process, it should be in code, it spawns
sessions, and when a session is finished, it should call a (something) part of code that will start the next state,
until we reach one of the final states"; then "A and A" to "the PR's state kept and owned, facts as events" and
"refused for every move once 3 days pass with no would-refuse". The same evening showed the cost of the old way.
orders#167's agreed fixes went Pushing, then Behind main, then Fixing as each check worked the state out again. The
push was lost when PR Watch's own rebase carried the review over without its staged part. API-8071's "done" from PR
open was refused and dropped. The ticket stayed in PR open for a week while Jira said Closed.
Then (2026-10-28, "all yes"): refusal for every move is switched on by a release, never by itself. It comes after the
flow watch reports 3 clean days and the maintainer says yes. The fixed branch order (bin/branchhold/record.py ORDER,
rebase before fixes) goes. The owner asks for each job. Draft, Held and Your call stay owned by the maintainer. But
the check moves Draft out once GitHub says ready (2026-11-05, as the old app followed isDraft, the copy rule). A check
sends only Merged and Closed as moves otherwise. Every other fact is an event to the owner (today any row,
bin/core/statemachine.py allowed()). The spec's new step 4 has seven parts, riskiest first
(dev/specs/state-machine.md).
Then (2026-10-29): when an owner is done and the picture holds several things to do, a fixed priority picks one, the
highest. (1) Merged or closed, which ends it. (2) A conflict with main, solved first. (3) Staged fixes, pushed. (4)
Behind main, rebased (seconds, so fixes and tests then run once on today's main). (5) A failing check, run again, then
fixed. (6) Review findings and teammates' comments, fixed. (7) A head not reviewed, reviewed. (8) Approved and green,
merged. A step that runs is never interrupted. What else is due waits for its done, then the priority picks again.
Why: orders #170, 2026-10-29 (Lena's comments and "behind main" came at once). PR Watch started the fix session at
16:34 and rebased the branch under it at 16:38. The maintainer: "there should be a priority to states, if from one
state you can get to multiple states, like rebasing, or fixing, then there should be a priority", then "yes" to this
order.
Then (2026-10-30, built in prw, `crates/features/pr`): a change you asked for in a chat sits in the priority between
behind main and a failing check. So the rework runs on a rebased head, and a merge never goes ahead of it. The job
that ends says what it leaves. A push or a rebase leaves a head that is not reviewed yet, and a rebase leaves the PR
level with main. The next state is picked on the picture as it is then. When the pick is the state the job just ended,
the PR waits for GitHub, so a fix that found nothing is not started again. A job's id is `<kind>-<key>-<version>` and
is kept on the row. An item's id belongs to one PR, and another PR's id is refused.

Then (2026-11-20): GitHub's word moves a card only when it holds, and your waits stay yours. A card leaves Your call by
itself once two checks in a row show that the GitHub fact that sent it there is gone. That fact is a conflict, behind
main or a red check. A Your call from a session's own call or a refused push keeps its old way out. A move into
Conflicts with main or Behind main needs the fact on two checks in a row, about a minute. Merged and Closed move at
once. Your call, Staged and Merge refused stay past their deadline. A reminder comes at 4 hours, and a Health row naming
the PR at 24 hours. Why: GitHub is wrong for a minute after a push or a base change. Orders #196 went back to Conflicts
10 seconds after its solve. Storage #219's first two checks read UNKNOWN as no conflict. A forced move out of your wait
would be the app guessing your choice. The maintainer, 2026-11-20, "your pick" on [state-fragile-4], then "your picks"
on [state-fragile-5] and [state-fragile-6] (topic state-fragile).
Then (2026-11-24): one exception to the rule above. A Your call that is behind main, with Auto-rebase on, leaves to
Behind main on two checks, whoever made the call (DECISIONS "A My PRs card that needs work on the branch gives a line
and a prompt"). Staged fixes and conflicts keep their hold, and so does a Your call the rebase made itself. Why: the
maintainer, 2026-11-24, "I don't see an issue with rebasing while something waits for me" on [rebase-1].

Then (2026-12-02, topic stuck-states): a state whose owner is gone counts its owner's job as ended. Fixing, Pushing,
Check failing and Reworking with no live owner session follow the picture after two checks, as a job's end does, not
after their 55 to 70 awake minutes. The owner's life is read from the session records, no probe. Why: ten one-off fixes
for Fixing came from one cause, a gone owner left the card to its limit (dig of 2026-12-02). The dev chat's pick; the
maintainer took it without going through the reasons, being busy (2026-12-02).
Then (2026-12-17, the dev chat added it): Reworking whose session is gone with nothing staged goes to Your call after the
two checks, and also at its time limit. It does not follow the picture. Why: the change you asked for is not in the PR,
and the picture of an approved, green PR would merge it without that change.

Then (2026-12-09, topic rebase-after-lost-lease): In review's owner is a review pass. Your own PR at In review with no pass
active or coming follows the picture after two checks. Why: ops#310 stayed at In review after a lost lease, because auto
review is off for ops and no review was coming. The maintainer said yes on 2026-12-09.

Then (2026-12-02, topic check-before-pr): a draft PR Watch opened is owned by the app until the app marks it ready. It
enters by the open-PR rows (SeenOpen, SeenReviewed) and goes through the review and fix states as an open PR of yours
does; a keep note `app-draft` marks it and no row is added. A draft you opened stays yours in Draft. The note ends when
the PR is ready, merged or closed.
