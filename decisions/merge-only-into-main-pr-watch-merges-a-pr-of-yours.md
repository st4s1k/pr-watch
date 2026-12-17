---
name: merge-only-into-main-pr-watch-merges-a-pr-of-yours
date: 2026-10-07
section: product
state: in force
---

# Merge only into main: PR Watch merges a PR of yours once it is approved and green, never one into another branch.

Merge
(`auto_merge.on`, off by default), the flow's last switch, merges at each check, inside the working hours, a PR of
yours with `gh pr merge --<method> --match-head-commit <the head it read>`. The method is squash unless Settings under
My PRs says merge commit or rebase. The PR's base is its repo's main branch. It is approved (GitHub's review
decision), every check green (none yet, it waits), mergeable, and not a draft. It has no open finding, fix only in
your checkout, teammate's comment or call on its card. No finding is left open by a review of an earlier head. No
private review runs or is queued. Never `--admin`, never GitHub's own auto-merge. The repo's branch rules decide. A PR
into another branch is never merged; its card says "not merged: its base is <branch>". A merge GitHub refuses is kept
with its answer (amber on the card) and tried again at the next check, once; a push starts again. A failure that is
not GitHub's answer (the network, GitHub down, the rate limit, the login) counts no try. It leaves an error record,
and the next check tries again. A merge is one line in Activity ("merged #73 · squash") and one notification. While
Merge is on, each card says "merges when approved and green" or what it waits for. The settings.log line names it
"Merge switch". Only a head current with main merges. In a repo without a Stale main check, a PR behind main waits
("waits: behind main"), and one not compared with main yet waits too. An updated head waits for its own green checks.
Where the repo has that check, the check decides. One PR merges per repo at a check. Main moved, so the others wait
for the next check, which compares them with it. A PR GitHub blocks (`mergeStateStatus` BLOCKED) while nothing on its
card holds it is not tried. Its card says why in amber, with the checks an open PR into the same base ran that it
never ran, else "a rule of the repo PR Watch cannot read". Its Checks line then counts only what ran and names what
never ran.
Why: the maintainer (2026-10-07): "to mineheader flow add Merge toggle", "merge only into main, never into another
branch", and "lgtm" to PR Watch merging by itself. GitHub's own auto-merge is off in the team's repos. Current with
main (2026-10-08, "queue 123"): a PR that removed a method broke main with no conflict. This was because a PR merged
just before it still called that method. Blocked (2026-10-13): "now what's holding the merge?", on a PR moved to main
from a feature branch, all green on its card. The checks a PR into main gets had never run on it.
Then (2026-11-14 12:01): with Merge off, a PR that is approved and green needs you. Its bar says "Merge on GitHub ↗".
Was: it folded as clean and nobody merged it. The maintainer, "your picks" to [app-ux-2].
Then (2026-12-17, the dev chat added it): "none yet, it waits" has an end. A PR with no check waits only in a repo where
another open PR has checks, and at most 30 minutes after PR Watch first read its head. The card names that time. A
restart or a re-read does not start the time again, only a new head does. Why: a repo without CI never gets a check, and
in a repo with CI some PRs change nothing that a check runs on. Both would wait for ever. The conditions above are now
one list (`Missing::of`), which the state machine, the merge and the card all ask.
