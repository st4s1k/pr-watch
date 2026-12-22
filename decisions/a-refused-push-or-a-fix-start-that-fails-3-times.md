---
name: a-refused-push-or-a-fix-start-that-fails-3-times
date: 2026-11-05
section: how-we-build
state: in force
---

# A refused push or a fix start that fails 3 times goes to Your call with the reason (2026-11-05).

After 3 failed
fix starts of one PR, the PR moves to Your call. Its card shows the start's text with Keep or Set aside. A push
that git or GitHub refuses (not the network) moves it at once. The card shows git's full answer, with every `!` and
`remote:` line, as one line of 300 characters. A push that fails on the network (offline, down, rate limit, login) still
retries at each check. The old app did the same for a push (bin/apppush/push.py). The two moves are in
dev/specs/state-machine.md. PR Watch still pushes over https with the gh login. This only shows the refusal.
Then (2026-11-06): Throw away on such a PR sends it on. The fix session starts at the head, or the PR goes back to
Behind main. The dev chat added this overnight to match Keep, which already sent the PR on.
Then (2026-11-06): Throw away is now called Set aside, and it no longer loses anything. It asks first in the page's
dialog and names the files, in these words. "Set aside N leftover files of <repo>#<n> and start the fix on a clean
copy? They are kept in a git stash until the PR merges." The leftovers are saved with `git stash push
--include-untracked -m "pr-watch: <repo>#<n> leftovers <time>"` in the PR's copy, then the copy is reset as before.
When the PR's worktree
is removed after the merge (or the close), its stashes are dropped, and no other stash. On 2026-11-06, the maintainer asked for a confirmation dialog on every dangerous action. Keep in a fix session is unchanged.
Then (2026-11-11 21:04): a rebase stopped in the PR's folder never fails a session's start. The PR's checkout
(`crates/features/push/src/stopped.rs`) gives it up for every start (fix, check, conflict and `prw checkout`). A live
session in the folder keeps it, as the rebase path has it. A Your call that only a stopped rebase caused is left by
the app itself. The next check gives the rebase up and sends the PR back to Fixing (Your call, `fix_again`, app).
Real leftover files still wait for Keep or Set aside. Why: on orders #196 a second rebase stopped in the folder
after the solved one was pushed. Three fix starts read it as "Unsaved changes" and the PR sat in Your call. The
dev chat picked it with the maintainer away, 2026-11-11 20:52; it can be undone.
Then (2026-12-22): only a start that fails for the PR's own reason counts. A fault of the whole Mac holds every PR
and ticket alike. Such faults are the database, no claude or agy, and an instructions list that cannot be read. Such a start
leaves the PR in Fixing, and the next check tries again. The unread list is one entry in Errors. Why: one bad
character in that list sent every PR to Your call, and each had to be brought back by hand.
Then (2026-12-22): the time a PR waits for such a fault is not its own. The 70 minutes of Fixing count from the last
start the fault stopped. A start that works leaves that moment in place, so the new session gets its time.
The card says why no session starts, until one does. Errors and Health are silent on a missing CLI while Automatic review is off.
Why: after 70 minutes of an unread list every PR still went to Your call and stayed there once the list was mended.
Why: the maintainer's quiz pick of 2026-11-05 22:20, for both starts and pushes. Two PRs retried a fix start every
2 minutes for hours on unsaved changes left by an earlier session. A third sat in Pushing because the log kept
only git's first line, and its second line named the missing `workflow` scope. The maintainer saw no need to
change the push path for that rare case, so https stays. Queue item push-refused-your-call, in the rust lane.
