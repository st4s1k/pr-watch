---
name: auto-rebase-is-off-by-default-one-switch-next-to
date: 2026-11-05
section: product
state: in force
---

# Auto-rebase is off by default, one switch next to the My PRs title, and never overwrites or guesses.

On, each
check rebases every PR of yours behind main (base main, not a fork, no private review running, inside the working
hours). It works in a worktree of pr-watch's own clone and runs the repo's Auto-rebase check. It pushes with
--force-with-lease=<branch>:<the head it read> and leaves one PR comment (below). It skips on conflicts, a failed
check and someone else's commits. It skips on your local unpushed commits or uncommitted changes in your checkout of
that branch. It skips on a push made meanwhile. A skip is red on the card and one warning in Errors. It makes one try
per (main head, PR head).
The check command is set only on the Mac, never from the phone.
Why: the maintainer wanted Auto-rebase toggleable beside My PRs. Each push reruns CI and may drop approvals, so it is opt-in. A command run on the Mac is risky from the phone, as the terminal is.
Then (2026-11-05): a rebase pushes only onto the heads it started from. The lease is on the PR's head at the start,
not on the picture, which the check refreshes every minute. If the base (main, or the PR below) moved since the start,
nothing is pushed and the job ends as a lost lease: "the base moved while the conflict was solved; the next check
rebases again". A job kept without a start head pushes nothing. Why: the maintainer's session reported that PR Watch
overwrote its two fresh pushes on a stack of three PRs. The conflict session ended after the check had refreshed the
picture, so the lease matched the new head and the old rebase went over it.
Then (2026-12-22, dev chat pick): the words are "the base moved while the conflict was solved; PR Watch looks again at
its next check". Why: with the switch off no check rebases a PR that is only behind.
