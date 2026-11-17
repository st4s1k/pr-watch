---
name: auto-fix-starts-the-tickets-dev-session-itself
date: 2026-10-07
section: product
state: in force
---

# Auto-fix starts the ticket's dev session itself when none exists.

With a PR's Auto-fix on, there may be open
findings (none gone to you) or a teammate's comment that waits for a session. If no session is on its ticket for
10 min, PR Watch starts one (bin/devstart.py, bin/devhands.py). The wait follows the rule above. Its own is not seen
gone. A session may claim it first, and "Start a new one" on the card ends the wait (bin/devsession/claimwait.py).
The session is Claude Code in a worktree of its own of the PR's branch, of PR Watch's own clone
(`<state_dir>/checkouts/.dev/<repo>-<PR>`). It tracks origin's branch, never your checkout or repos[].folder. It runs
in a window of its own on PR Watch's tmux server, named so it is no review's (`pr-watch+dev-<repo>-<PR>`). The open
findings are in its first prompt. It follows PR Watch's own fix skill, `pr-fix`, never your own skills (the rule
"Auto-push needs no dev session"); without it installed nothing starts, a call. It runs in don't-ask mode with a
list fixed at its launch (the rule "Auto-push needs no dev session", its Then of 2026-10-12). PR Watch's guard is on
top (the rule "PR Watch's own sessions run under a guard"). From its launch it has the ticket. It
debates, fixes and pushes per Auto-fix's rules. One start per ticket, in a process of its own. At most 3 of them
run or start at once. One that finds a session of yours on the ticket by then (or Auto-fix off) stops quietly. The
card says "Auto-fix: started ABC-123's session · fixing f1, f2" with Open terminal (its window here). One it cannot
start says why in amber. The causes are no clone, 3 running, the branch gone and Claude Code not logged in. A session
that ends within 2 min or before the ticket kept it is a cause too. It is a call ("needs your call", notified once per
reason), tried again at the next check. A session that comes meanwhile clears it. One that ends later is said once.
The ticket then asks which session is next, and nothing starts again by itself. Its worktree
stays while the PR is open (a next start takes it up, staged work and all). It goes once the PR is merged or closed.
Told about another PR of the ticket, the session first gets a worktree of that PR's branch at the same place
(`<repo>-<PR>`). The message's first line names it. The worktree goes with that PR's card. It
is yours, not a review pass. It is not on the Sessions sheet and never rogue. The page grows by about 2 KB for it (the
line's states, their gallery states). tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-07), on a card with Auto-fix on, a grey "No Claude session on <branch>: the next one
you open there is told at its first prompt" and nothing happening: "also again unclear ... autofix is on, no
terminal session, no communication seems to be going on", then "queue it". A worktree per PR: on 2026-10-09 such
a session was told the findings of three more PRs of its story once its first PR merged. It had a checkout of the
first one's branch only, and kept reading that PR.
Except (2026-10-16): while a story builds by itself, each PR gets a fix session of its own, at once (the rule "In
the automatic flow each PR gets a fix session of its own").
Except (2026-10-20): with Fully automatic on, a fix session that ended starts again by itself when work comes that
it did not take. That work is a finding, a teammate's comment, a failing check, or a handed change newer than its end
(takeover.newer()). This replaces "nothing starts again by itself" there. Elsewhere the card's menu offers "Start a
new fix session" first, then only live sessions of that ticket's story. Why: the maintainer (2026-10-20): "1 yes", to
"with Fully automatic on, should a fix session that ended start again by itself when new work comes in?".
Then (2026-10-27): a fix session that ends while its PR still has work
waiting is started again, once. It may end by itself, or by End it on Sessions. The work is a staged fix, an open
finding or a teammate's comment. This holds only while its PR's Auto-fix is on (Fully automatic turns it on). If
that one ends within 30 min too, the ticket asks which session is next, as before. A PR with nothing waiting still
asks. The maintainer, after #121 sat still behind the question: "restart if work is waiting, queue it", then "on
auto-fix / auto-flow" and "autofix is a part of auto flow".
Then (2026-10-27) for state machine step 5 part 1 the session is named `fix-<ticket>-<repo>-<PR>`, started again `-2`
(the rule "In the automatic flow each PR gets a fix session of its own" below). Old names stay until their sessions
end.
Then (2026-11-12 12:06, fix-starts-at): with no session of yours on the ticket, the fix session starts at once, at
the check that finds the work. The 10 minutes for a claim are gone. With a session of yours on the ticket, PR Watch
tells that session at once and the card names it, as before. The fix session takes the PR only after that session
left an item unanswered for 10 minutes. A claim made before the check still stops the start. Why: on orders #196
three comments of a teammate sat from 11:57 to 12:07 with nobody on them. The 10 minutes were for a session that
did not run. A reason on the card would have read as a duty on the maintainer. The maintainer: "ok your pic".
Built by the item `fix-starts-at-once`.
Then (2026-11-12 17:19, claimed-session-told): a claim on the ticket no longer hides the PR's work from a running
session of yours. PR Watch tells that session each open item once. The fix session still never starts on a claimed
ticket, and the message then says nothing of a takeover. Why: on orders #206 the card named ORD-034-orders as the
owner of two findings for 7 minutes, and nobody had told it. API-5109 carried an own-task claim of 2026-11-09, and
the code tells your session only when no claim holds the ticket. The dev chat decided, the maintainer remote.
Built by the item `claimed-session-told`.
Then (2026-11-12 13:03, session-no-end): a fix session you stop is not started again. The words "or by End it on
Sessions" of the Then of 2026-10-27 go. A session that ends by itself still starts again once. The rule is "A
session you stop holds its work at its stage".
