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
that one follow, base first. The same skips, comment ("Rebased on #149 `472b1ff`, which is now on main `20b8045`. This
PR's diff is unchanged.") and carried-over review apply.
Only pr-watch's own pushes count (kept with the base PR's result, its last five). A PR whose base someone else rebased
is left alone. One passed over (its private review ran) moves at a later check while Auto-rebase is on, or by Rebase
now on its own card. Rebase now's question names the PRs that follow.
Why: the maintainer, on a PR red "Conflicts with feature/…" after Auto-rebase rebased its base PR on main: "why is
this not rebased yet?", then "yes queue it as bug"; `git rebase --onto` applied clean.
A push PR Watch's own fix session made on Auto-push's word counts as pr-watch's own (2026-10-16). The PRs built on it
move at the next check, the same way ("Rebased on #107's new head `1d428fc`."). A stacked move that conflicts says
"conflicts with #107's new head 1d428fc: <files>" on the card and in actions.log. With the PR's Auto-fix on it is
handed to the PR's session as a change (`pr-watch-ctl.sh change`), once per (that new head, the PR's head).
Why: a story's #108 sat on #107's old head, DIRTY, for 30 minutes after #107's fix session pushed, and nothing said
so. The ticket's session had to ask and rebase four PRs by hand.
