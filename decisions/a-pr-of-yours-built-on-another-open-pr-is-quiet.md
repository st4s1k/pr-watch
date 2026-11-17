---
name: a-pr-of-yours-built-on-another-open-pr-is-quiet
date: 2026-10-05
section: product
state: in force
---

# A PR of yours built on another open PR is quiet when that PR moves: grey "Base moved", red only on a conflict.

Behind its base PR with nothing in conflict, it is grey **Base moved**. It is folded with the quiet ones
(never "needs you", also while queued or reviewing). Its line is muted, "Base moved: 1 commit of feature/x (#72) is
not in this branch", Copy as prompt kept. A conflict with that PR is red **Conflicts**. Red as before: a rebase of
it that skipped, behind main, or behind a base branch no open PR has.
Why: asked "red 'needs you', or quiet grey 'base moved'?", the maintainer, 2026-10-05: "ok" to grey, red only when
the move makes a conflict. Rebasing on every push of the base PR is churn. The rebase that counts comes when the
base merges, and Auto-rebase does that one.
