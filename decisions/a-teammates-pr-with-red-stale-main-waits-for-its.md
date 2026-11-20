---
name: a-teammates-pr-with-red-stale-main-waits-for-its
date: 2026-11-19
section: product
state: in force
---

# A teammate's PR with a red Stale main waits for its author, not for your approval (2026-11-19).

While the repo's Stale main check is red on its head, the PR sits in Author's turn with "Author must update the
branch". This holds even when its review found nothing outstanding. The red Stale main pill stays and opens the PR's
page as before. When the check turns green the PR returns to Ready for your approval by itself, with no new review.
This changes "The Stale-main check lives in each repo as a GitHub workflow, not in pr-watch" for this one case. The
card is still never held, and a review still does not wait for it. The band no longer asks you to approve a branch that
must change first. Why: updating the branch drops your approval in this repo, and your approvals on orders#251 were
dismissed after pushes. So approving first is wasted. The case was orders#218. It sat in Ready for your approval,
"Reviewed at 7979cce, nothing outstanding", with the red pill showing and the branch 19 commits behind main. The
maintainer (2026-11-19 16:45) on the card: "this is confusing". At 16:52 the maintainer said "yes" to: "Should a teammate's PR with
red Stale main wait for its author? Until Stale main is green, it sits in 'Waits for author' with 'Author must update
the branch', and comes back to 'Ready for your approval' by itself after that."
