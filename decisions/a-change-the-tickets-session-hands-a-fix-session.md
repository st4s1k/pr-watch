---
name: a-change-the-tickets-session-hands-a-fix-session
date: 2026-10-09
section: product
state: in force
---

# A change the ticket's session hands a fix session goes through PR Watch; the fix session stages it and PR Watch pushes.

`pr-watch-ctl.sh change <repo> <pr> "<what>" [--why <link>]` (bin/handchange.py, bin/handed/) keeps it as
h1, h2, … and tells the PR's fix session at once, with Auto-fix on or off. The card lists it as an open item of that
session (Nobody yet with none). The fix session stages it and runs `settled <repo> <pr> <h-id> fixed "<what it did>"
[--folder <path>]`. The review reads that local work, as a teammate's comment fixed. Auto-push holds while one is not
done, waits for the review's read, then gives the same word to push, also with no finding fixed. A word relayed by
another session still never moves a fix session. The dashboard grows 1.9 KB for the card's item and its gallery state,
and `dashboard_bytes` is raised.
Was: A change the ticket's session hands a fix session goes through PR Watch and gets its push word.
Why: the maintainer, 2026-10-16, on a fix session that staged the architect's answer the story's session sent it,
tests green, and waited. PR Watch's word came only after a finding or a teammate's comment settled. The only way round
was to mark a teammate's comment fixed.
How it takes a PR from your session (bin/takeover.py). Your session on the ticket was seen gone, after the same 10 min
in which a session may claim it. Or an item told to it since it has the ticket, open now, has had no reply, ack or
not-mine for 10 min. The clock's reminder is not sent then, because it would wake the session the PR is taken from. A
teammate's comment alone starts it too. The session it starts has the ticket from its launch, and nothing is told
until it is first seen running. On every PR of the ticket, the failing checks and comments yours was told go to it
again. Your session's later claim, ack, not-mine, reply or word on a comment is refused with "api #199 is taken: PR
Watch's own session fixes it now …". Picking it in the card's session name menu gives it back. A session PR Watch
started is never taken from, and one that ended by itself is not started again by itself. The card: "PR Watch's own
session fixes this: no session of yours answered in 10 min" (or "API-12 ended"). The page grows by 343 bytes for it
(the line's words, a gallery state), and dashboard_bytes is raised by that.
Then (2026-10-12) its command list is fixed at its launch, as a review pass's is (bin/fixtools.py). It runs in
don't-ask mode. What is not on the list is refused, and nothing waits for you. On the list are the build and test
commands of the repos it may work in, read from their build files (bin/guard/buildcommands.py). Never a step that
deploys, publishes or releases. Then git's reads, `git add`, `git commit --amend`, and `git push
--force-with-lease=<branch>:<old head> origin HEAD:<branch>`. Then gh's reads of the PR and its runs, and its
description and push note from a file. Then PR Watch's own command (pr-fix's words only) and reads, its threads listed
and resolved through `watch-prs.py`, and the ticket printed by its fetch. Only the skills pr-fix, check-reference and
writing-std load. A skill's own allowed-tools go without asking, and jira-ticket's run `curl` and `python3`. It writes
only in PR Watch's dev worktrees and the temp folders. The guard stays on top. The push goes only to its own branches,
also the ones given later, and PR Watch's command only with pr-fix's words. Allow rules in your settings and in the
repo's own Claude settings still add to the list, as for a review pass. The build and test commands run the repo's own
code, which no list or guard sees inside. A command it needs and is refused, it reports in Errors. The session on a
ticket (pr-implement) runs in Claude Code's auto mode instead ("A background session's allowed list stays tight").
Why: the spec the maintainer said yes to (2026-10-09). "Its command list is fixed at start, like a review pass's: the
repo's build and test commands, git add, commit --amend, push --force-with-lease to that branch only. Nothing else
pushes."
Then (2026-10-12) its hold, the pull note and its end. Your checkout holds it as Auto-rebase reads it (the rebase
feature's local_problem()). That is when the repo's Local folder has commits on the branch not on GitHub. Or a
checkout of the branch has uncommitted changes. Or a rebase of it runs. A branch only behind, at a commit PR Watch's
clone holds, is not held. GitHub had that commit (a head before a force-push, its own among them). Then the start is
held for the whole ticket while any of its PRs is (bin/devsession/fixhold.py). So is the word to push for a session PR
Watch started. It is a call on the card that says why, notified once per why. The next check after it is cleared
starts it. "Changes the review did not read" in your checkout count as uncommitted changes. The review reads its own
worktree, never yours. Its push is kept as its own (the session's id). A session of yours on the branch whose checkout
lacks that push hears once, at its prompt, while it is the PR's head. It hears "PR Watch pushed <sha> on <branch>:
pull before you work" (bin/pullnote.py), unless you stopped telling it or it said the PR is not its. It ends
(bin/devend.py) once no PR of its ticket with Auto-fix on has anything left for it. That is findings or comments open,
staged work Auto-push is to have it push, or a reply to post. A failing check told to it counts too (an ack is no
fix). Nothing is left once its push is seen, its PR is merged or closed, or the rest is settled with nothing to push.
Settled means agreed, or gone to you after 3 rounds (the spec's "or after 3 rounds with no agreement"). Or it ends
once you give the ticket to a session of yours on the card, even if that one claims it after. It is told once, in its
window, that the PR is no longer its, and its claims and answers are refused. Its window closes when Claude Code's
list shows it idle, or 10 min after it was done, idle or not. One done that exits by itself ends the same way. The
hold's git reads never fetch from GitHub (GIT_NO_LAZY_FETCH). A commit PR Watch's partial clone lacks is not on the
branch's history it knows. Its record and the ticket's go, and PR Watch never picks it again for the ticket's PRs. So
a new finding or comment starts one again. One that ended by itself before it was done still does not start again by
itself. Work that comes before it closes makes it not done again.
Why: the spec the maintainer said yes to (2026-10-09), "Holds" and "After its push", and the item's part 4: "the hold
while your checkout has unpushed work on the branch, the pull note to a session that opens there after its push, and
its end once the push is seen and the replies posted, or once you give the PR back on the card".
Then (2026-10-27), state machine step 5 says no push word. The fix session reports "fixes staged" and PR Watch pushes
with a lease. The maintainer: "Yes, PR Watch pushes".
Then (2026-12-02, the dev chat added it from item "A fix session can reword a commit through PR Watch", with the maintainer away).
PR Watch hands a change itself, by "PR Watch", once per ask. That is when a teammate's answered or resolved thread asks for the commit
message and the head still has the old one. The change carries the reviewer's link and the head's message. The session stages the new message
with `prw settled <h-id> fixed --message-file <file>` and PR Watch pushes it. There is no fifth outcome. Why: accounts#187's resolved
thread asked for a commit message that nobody changed.
