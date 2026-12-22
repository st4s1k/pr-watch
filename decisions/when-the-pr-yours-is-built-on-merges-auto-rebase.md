---
name: when-the-pr-yours-is-built-on-merges-auto-rebase
date: 2026-10-06
section: product
state: in force
---

# When the PR yours is built on merges, Auto-rebase sets your PR's base to main first, then moves it onto main.

A PR of yours gets `gh pr edit <n> --base <default branch>` when three things hold. Its base branch has no open PR.
The newest PR there is yours and merged into the default branch. The base branch is gone (deleted with the merge).
Then only its own commits (after the last one it shares with that PR's last head) are rebased onto main. It has
Auto-rebase's skips. Its comment says "merged", never "rebased", for the PR below, "#152 merged; rebased on main
`b8c1d0d`. This PR's diff is unchanged." One on main already gets only the new base; a base GitHub refuses to change
is a skip, red, nothing pushed. A PR on someone else's open PR, or on a branch that lives on (develop), keeps its
base.
Why: #153 (2026-10-06). GitHub Enterprise deleted #152's merged branch but left #153 on it. So it kept the deleted
base, showed its old head and DIRTY after the push, got no CI, and its note said "#152 was rebased on main". On 2026-10-08, the maintainer suggested PR Watch adopt that trick from ticket-workflow and queued #123.
Then (2026-11-05) it also runs for a PR in Conflicts with main, before any conflict session. Why: #139 sat in
Conflicts after #138 merged and its branch was deleted, since only Behind main set the base (55b817186).
Then (2026-11-10) a PR Watch session never sets that base or rebases itself. A team rule in the maintainer's own
skills says the session does it at once. That rule holds only for sessions the maintainer runs by hand.
Why: a build session planned `gh pr edit --base main` for after the merge. The guard refuses its rebase and push, so
the PR would be left half done. The maintainer chose PR Watch for that role. Items: bugs `session-never-retargets`, app `session-github-words`. Then (2026-11-10) the session sets a base only for one the plan got wrong. That is while the PR below is open or the base is a plain branch. After the PR below merged it never does.
Then (2026-11-20) a PR already on main, with the squash-merged PR of yours in its history, gets the same move of its own commits, found by history. Rebase now takes it too.
Why: GitHub moved the base to main and called the PR conflicting, and nothing took it: the base was never the merged branch.
Then (2026-12-22) the start of the move is the commit of the merged PR that yours stands on: its last head, or an older head PR Watch pushed over.
Why: PR Watch rebased the PR below while yours stayed on its older head. After the merge, its old commits were replayed on the squash that holds them, and that made a conflict.
