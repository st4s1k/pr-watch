---
name: auto-fix-pushes-once-everything-is-settled-what
date: 2026-10-07
section: product
state: in force
---

# Auto-fix pushes once everything is settled; what waits for your call shows plainly.

With a PR's Auto-fix on, its
Auto-push lets your session push the settled fixes. Auto-push sits beside Auto-fix, on by default, per PR
(`<state_dir>/fixpush.json`, bin/fixpush/; each flip a settings.log line). Once every finding is settled, pr-watch
tells your session to push the fixes, once per work the review read. Settled means fixed and checked by the review on
the staged change, or agreed not a problem, none gone to you. Your session is to push them once the tests it ran for
them pass. The fixes are folded into the PR's one commit and force-pushed with a lease on the old head, not added as a
second commit. Its own rules write the commit message and any PR comment (bin/pushfixes.py; "A PR of yours keeps one
commit", below). The message names each finding and comment (f1, c812) with its few words. It has no commit message
and no git command. The code never names a skill or a commit style. pr-watch never commits or pushes (except with no
dev session, in "Auto-push needs no dev session", below). A push whose `git diff <reviewed head> <new head>` has the
patch id the review read counts as reviewed before the push, whatever the commits. It may be a new commit on top, or
the PR's commit amended with the fixes and force-pushed (with a lease, the session's own rule). Any other change (a
newer base, other edits) is a recheck, as any push. Your session is not told while your checkout is off the PR's
branch, or its change over the head reviewed is not the read one. The card says why under the findings ("not pushed:
changes the review did not read are in src/db.py …"). It is a call. Once cleared, your session is told. A commit of
your session's after it was told holds nothing. Done, once the watcher or the card's read sees the push of a work your
session was told to push. The card then says "pushed 4a1b2c3 · fixed" and what, in words (bin/pushseen.py; "A card
names items in words"). Off: staged, "all agreed · ready to push", as before. A call is what waits for your decision
(a finding gone to you, a push held by what only you can clear; bin/needsyou.py). The card's first line ends with an
amber "needs your call" (· 2 for more). The card opens and comes first in My PRs. The page's header shows "Needs you ·
2" (a click opens the first), and the menu-bar panel the same. The icon's count adds them (with "1 needs your call" in
its menu). Each new one notifies once (the Notifications switch and the hours decide).
Why: the maintainer (2026-10-07): "how about we change one rule, I don't want to always manually approve changes with
autofix", "lgtm" to the plan, then "but I need to see it evidently in UI that something is waiting for my call". It
replaces "no no push, just staged" for a PR whose Auto-push is on. 2026-10-08: "auto-push follows dev session
convention on pushing", then "yes" to the plan. It replaces pr-watch's own commit ("Review fixes: f1, f3") and "never
a force push". A dev session's own convention may fold the fixes into the PR's one commit and force-push it with a
lease. It may say what the push was in a PR comment of its own.
Teammates' comments count too (2026-10-07, "Teammates' comments on your PRs", below). Every open one is settled by
your session's word before the word to push. Settled means fixed, read by the review after it was said, or not
changed; none "your call", none with no word. The message names them with the findings ("c812: lena at src/db.py:42:
<why>"). bin/pushready.py says what waits.
Then (2026-12-01, settles-by-itself): a review's note left "not changed" with no reply is settled, as it has no thread to
reply in. An approval whose inline comments are all answered or resolved is no open comment. A PR in Your call for
open comments leaves it by itself once nothing is open. Why: the maintainer's own approved and green PR stayed there
with nothing left to answer.
