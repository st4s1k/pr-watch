---
name: a-rebase-by-pr-watch-moves-the-prs-of-yours-built
date: 2026-10-16
section: product
state: in force
---

# A rebase by pr-watch moves the PRs of yours built on the rebased one.

When Auto-rebase or Rebase now pushes a PR
of yours from head O to N, the PRs built on it follow. Each open PR of yours whose base is its branch and that still
holds O gets its own commits moved onto N (`git rebase --onto N O`). They are pushed with lease. Then the PRs built on
that one follow, base first. The same skips, comment ("Rebased on #149 `d4caaa5`, which is now on main `b8c1d0d`. This
PR's diff is unchanged.") and carried-over review apply.
Only pr-watch's own pushes count (the last 20 heads PR Watch pushed over are kept with the base PR). A PR whose base
someone else rebased does not follow that push. Its own turn rebases it once it is behind its base. When no old head of
the base is under it, that turn starts at an old head of a PR below the base. It takes the nearest PR and its newest
head that the base itself no longer holds (2026-12-22). When git cannot answer, nothing is rebased or pushed. Its session, when one holds it, is told the same start. Why: PR Watch amended the
lowest of three PRs and a session moved the middle one. The top one's rebase then replayed the lowest one's old commits
and stopped on a conflict that was none.
One passed over (its private review ran) moves at a later check while Auto-rebase is on. Rebase now on its base
leaves a note that moves it too (below). Rebase now's question names the PRs that follow.
Why: a PR turned red with "Conflicts with feature/…" after Auto-rebase rebased its base PR on main. The maintainer asked why and queued a bug fix. A `git rebase --onto` applied clean.
A push PR Watch's own fix session made on Auto-push's word counts as pr-watch's own (2026-10-16). The PRs built on it
move at the next check, the same way ("Rebased on #107's new head `b41aec2`."). A stacked move that conflicts says
"conflicts with #107's new head b41aec2: <files>" on the card and in actions.log. With the PR's Auto-fix on it is
handed to the PR's session as a change (`pr-watch-ctl.sh change`), once per (that new head, the PR's head).
Why: a story's #108 sat on #107's old head, DIRTY, for 30 minutes after #107's fix session pushed, and nothing said
so. The ticket's session had to ask and rebase four PRs by hand.
A PR built on it that a session of yours holds, or that is claimed, is not moved, by a check or by Rebase now. Its
session is told, once for each new head of the base (2026-12-22). With Auto-rebase on, the next check after that session moves it, also when
the base moved more than once meanwhile.
It also waits while PR Watch's own work runs on it (2026-12-22). That is a conflict its session solves, a solved
conflict not pushed yet, or another job. The next check after that work moves it, with Auto-rebase on or when Rebase now
moved its base (below).
A PR in Fixing whose fix session lives counts as such work (2026-12-22). In any other state a fix session holds nothing
back. A PR in Your call moves only by Rebase now, never by a check, until you answer it. Why: the check moved a PR out of
Fixing under its session. git refused the rebase over the changed files, and the finished fix was refused at hand-in.
A private review holds a PR back only while it is running or ending, not while it is queued or paused (2026-12-22). A
press of Rebase now on the PR below leaves such a PR where it is, and moves it once the review ended.
Rebase now is your word for the PR and for those built on it (2026-12-22). A PR that cannot move at the press is noted, and
the first check at which it can move moves it. That holds with Auto-rebase off and outside the working hours too. It covers
PR Watch's own work above, a private review, fixes that wait for your push, and a PR with no step to Behind main. A later check still leaves
a PR in Your call to you. The note goes when the PR moved or met a conflict, or stands on the new head. It also goes when
either PR is closed or merged, and when you press Rebase now on it. actions.log says once that it waits and once that it moved. A PR your own session holds at the press gets no note, its session is told.
Why: with Auto-rebase off nothing moved such a PR later. It stayed on the old commits until GitHub reported a conflict.
