---
name: findings-that-stand-keep-your-dropped-approval
date: 2026-10-13
section: product
state: in force
---

# Findings that stand keep your dropped approval gone; the card says so and offers Approve again.

end-pass
`--verdict request` writes the head of the approval its lock dropped in the PR's mark (`dropped`). The one more try of
a lock it left on does the same (bin/locksleft.py). On a Full review the card says "Your approval of <commit> was
dropped by this review: its findings stand" and has Approve again, but not while a review runs. Approve's press, at
that head, only when you press it (dashboard/approvepress.py). Both go with a new push, after the press, or once
GitHub counts an approval of yours there again (cardread's `myApproval`). A later pass at that head with no verdict,
or with findings again, keeps the mark. The page grows 1.6 KB (the line, the button, the tour stop): `dashboard_bytes`
raised by that alone.
Why: the maintainer (2026-10-13), "I think your picks are reasonable". Putting the approval back over findings that
stand would be a false "approved".
Then (2026-11-08 20:40): a finding on code the PR did not change carries the tag "Already there". It shows on the card
(and in a comment on others' PRs). It holds neither the dropped approval nor Ready to merge, because the bug is
already on main. Why: the post "How the Claude Code team does code review" tags findings that were there before; the
maintainer's "yes" to [review-lessons-1].
Then (2026-12-07): a finding is "Already there" only when main has the same defect without the PR. A defect the PR
makes reachable or worse holds, even on a line the PR did not change. On your own PR, a finding that holds it back
means the card needs you, even while a session works on it. Why: two critical defects a PR caused in files it did not
touch held nothing; the maintainer's quiz answer "List every counted one" to [findings-hidden-1].

Then (2026-12-10): a review lock can drop your approval on commit H during a re-review on that same commit. If the pass ends on commit H with no findings holding approval, PR Watch puts your approval back on its own, even with auto approve off. It then clears review-dropped and review-offered. Why: you already approved commit H, and the lock took your approval away. The maintainer picked this in [reapprove-dropped-1].
