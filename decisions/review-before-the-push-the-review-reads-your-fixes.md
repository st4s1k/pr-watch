---
name: review-before-the-push-the-review-reads-your-fixes
date: 2026-10-07
section: product
state: in force
---

# Review before the push: the review reads your fixes in your checkout, read only, so you push once.

When the
session that fixes says "fixed locally" (or Auto-fix staged it), the review runs `localreview.py read`. It reads git
status, the commits since the head it reviewed and the diff against it. It reads them in the folder or the diff your
session's reply names (its newest since the review). Only a clone or worktree of that repo with that head counts. It
runs with no optional locks (nothing written, not even the index). A clone with another branch checked out counts when
its copy of the PR's branch moved off that head. Its commits are read (`git diff <head> refs/heads/<branch>`). The
reply names it: `--diff <file>`, `--folder <path>`, or, for a reply that says fixed with neither, the folder it runs
in. That folder is checked as the reply is sent. One that cannot hold the fix is refused at once in your session, "Say
where the fix is: --folder <your worktree> or --diff <file>", and nothing reaches the review. Your session's word that
it fixed a teammate's comment (`comment … fixed`) names its fix the same way, and the "fixed locally c<id>" message to
the review carries it. The review never reads a folder no reply named. With none named, it asks your session. A diff's
push is compared in pr-watch's own clone. It is one pr-watch command on the review's list, not `git -C` rules. The
list is fixed when the session starts, and the folder is named after. It keeps the diff's patch id (`git patch-id
--verbatim`, the prefixes fixed, so spacing counts). Only then may it mark a finding "fixed locally" (done comes with
the push). A new finding goes only on a line that work changed (`localreview.py add`). With nothing left open, the
review says "ready to push" and the card says "all agreed · ready to push". The card is amber, because it needs your
push. With Auto-push on, it says "all agreed · your session pushes it" (see "Auto-fix pushes once everything is
settled", above). A push whose change over the reviewed head has that patch id moves the review to the new head with
no pass. Each open finding must have been answered by the review after that read. Answered means marked fixed locally,
not relevant or open again, or a verdict on your session's answer. It also means an agreed fix only once marked, or
raised in that work. One gone to you needs none. It is marked "reviewed before the push", its summary "At <head read>,
before the push: …". The push is seen by the watcher, the card's read or Review now, automatic review off too. Any
other push is a recheck, which opens a finding fixed locally again if it is still there. An Auto-rebase that changed
no patch carries the read with the review. The staged work is checked against the new head. The same change keeps the
read, and another change takes it back and the review is asked to read it again. A test run on another head is of the
"same patch" only when git range-diff marks every commit "=".
Why: the maintainer: "maybe we don't need to check PRs if my session can tell the reviewer where the local repo is, so
that I won't have to push multiple times into the PR, but fix locally until the reviewer is satisfied". 2026-10-07, a
PR of the maintainer's. The review read the fix for f1 but never marked it. The push of that work was carried over
with no pass and f1 stayed open at its old line. Its summary said "same patch" of a changed one. 2026-10-08: a session
amended its fix on the PR's branch in its clone, then checked out another branch. The read skipped that clone, read PR
Watch's own checkout at the head and said "no change".
2026-10-28, orders#167: the push job held the branch, an Auto-rebase asked, and the push's own turns yielded to that
ask for an hour. The rebase then carried the review and dropped its read, so the settled fixes were never pushed and
the card said Fixing. The maintainer said "you should fix the problem permanently".
2026-10-09: a session fixed a PR in a clone in its own scratchpad and sent the fix with `--diff`. The read found no
folder and marked nothing fixed locally. It named a removed worktree "not a clone".
Then (2026-10-12): "The review cannot find your session's local fix" came 6 times in 4 days, each time from a new
place. The places were another branch, a scratch `git clone --local`, a worktree the session made, a diff only. Each
place was one more patch to the guessing. The maintainer asked for "the real cause and a real fix", then "yes queue
it" to this. The session that made the fix says where it is.
Then (2026-10-12): a teammate's comment said fixed named no place, so a round with only a comment fixed was never
read. The review asked where the fix was, and your session had no reply to answer with.
Then (2026-10-31): a review carried to a new head with no pass names the new head in its summary, "At <new head>, read
before the push: …" (was "At <head read>, before the push: …"). It applies where the review is carried over a push.
prw does not do that yet, and the old app's bin/localreview.py stays as it is until the switch removes it. Why: the
maintainer, quiz "the new head". The old head's sha looked stale next to the PR's new head.
