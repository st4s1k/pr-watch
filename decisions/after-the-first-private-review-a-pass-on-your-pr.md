---
name: after-the-first-private-review-a-pass-on-your-pr
date: 2026-10-12
section: product
state: in force
---

# After the first private review, a pass on your PR is a recheck, as on others' PRs: it converges.

Self-start
prints the head reviewed and the range since it (`git diff`, or `git range-diff` after a rebase). The pass reads the
changed lines and the code they call and that calls them. It checks each earlier finding (fixed, still there, no
longer true). It raises a new finding outside the changed lines only for a real defect (wrong behaviour, data
loss, a race, security). One marked Done or Not relevant is never raised again. The card says "recheck since
984cff9". The first review stays a full one. A full review comes back with Review now (Go first only moves a pass
ahead). It comes back by itself when 40 % or more of the PR's lines changed since its last full review. GitHub's
compare measures that when the head only added commits. After a rebase or a rewrite, it uses the changed lines that
differ between the PR's diff then and now. A full review also comes back with a merge commit since the last review.
It can hold any edit, and range-diff skips it, as for others' PRs. The range-diff of a rewrite pairs each commit with
its old self (`--creation-factor=100`).
Why: the maintainer asked why PR Watch kept finding more items to fix on their PRs after each round. They also asked whether the recheck rule was too narrow and hiding issues. The recheck reads the code around the change too, and a real defect is raised wherever it is. Then (2026-10-12, a bug): a rewrite was not measured. So storage PR 198's one commit went from +353 -299 to +41 -1200 and stayed a recheck. Git's default range-diff paired nothing, so the pass saw no patch diff.
