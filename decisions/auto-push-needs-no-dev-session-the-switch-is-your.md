---
name: auto-push-needs-no-dev-session-the-switch-is-your
date: 2026-10-09
section: product
state: in force
---

# Auto-push needs no dev session: the switch is your yes, and PR Watch folds the staged fixes in and pushes.

With a
PR's Auto-fix and Auto-push on, and your dev session open and on the PR, it fixes and pushes, as before.
The Auto-push switch is your yes to that push. The word to push says so, and the session does not ask you again. It
asks only when its staged work is not what the review read, or the tests fail. With no dev session for the PR, or no
answer from it in 10 minutes, PR Watch starts its own Claude session. It works in its own checkout of the PR's branch.
It fixes, runs the repo's tests and folds the fixes into the PR's one commit. It force-pushes with a lease on the old
head, and posts the push note and the replies. The rules are the same as a dev session's. It holds while your checkout
has commits on that branch that are not pushed, or changes the review did not read. The card says why (a call).
That session follows PR Watch's own fix skill (`skills/pr-fix`, shipped like pr-review). The skill says where to look,
what to check and how to push, from the config and the repo itself. It never uses your own ticket-workflow or local
skills, which are tied to your folders. Merge stays PR Watch's (Auto-merge). This replaces "pr-watch never commits or
pushes" ("Auto-fix pushes once everything is settled", above) for that case only.
Was: Auto-push needs no dev session: the switch is your yes, and PR Watch's own session pushes when yours is not
there.
Why: on 2026-10-09, on a PR with Auto-fix, Auto-push, and Auto-merge on, the fix waited because the dev session had ended or needed user consent. The maintainer left it to our pick on coupling auto-fix, auto-push, and auto-merge to a dev session. They asked for a stripped-down fix skill in PR Watch rather than tying to local ticket-workflow paths.
Then (2026-10-27), state machine step 5 says no session pushes on Auto-push's word. A session stages and reports
"fixes staged". PR Watch folds the fixes into the one commit, pushes with a lease and posts the replies the session wrote, as the maintainer confirmed.
Then (2026-11-06, the dev chat added it, from the picks on fix-beside-ticket). Your session first holds at every way
in, not only the automatic start. Your session is on the ticket when its name carries the ticket's key, its story's
key or its story's title number (the board's "ORD-728-orders"). The name keeps the tie when the session changes
branch. While it holds, Set aside (was Throw away) and Keep clean the copy and move the PR on, but start no fix
session. The next check starts it once the hold is gone. The card's start word still starts one. A fix session that
already runs hears no new item or reminder while the hold stands; the ticket's session has the review round.
`prw settled <id> not-mine` takes a comment's id too, kept as "not changed", with nothing posted. A public reply never
names a session. It says what changes or why not. Why: on 2026-11-06 two fix sessions started beside ORD-728-orders
and did its work twice, and a reply on a PR said "ORD-728-orders takes this one".
Then (2026-11-06, 13:55, from reply-not-seen). Your session that holds a PR is told what waits on it, as the old app
did (bin/devtell.py). Each new comment is told once, by its own id, with its text. A reply in an old thread counts as
new. An item told to your session may get no reply, ack or not-mine for 10 min. Then the fix session takes over, but
never while your session waits at a prompt. The card says who holds the PR and since when (bin/takeover.py). Why: on
2026-11-06 Lena replied on orders#182 at 09:46. PR Watch told nobody. ORD-728-orders sat at a prompt, and the
maintainer had to tell the fix session by hand. Quiz pick "Old app's rule".
