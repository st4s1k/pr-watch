---
name: a-my-prs-card-opens-with-ready-or-not-ready-n-left
date: 2026-10-19
section: product
state: in force
---

# A My PRs card opens with "Ready" or "Not ready · N left"; its fold lists only the points not green, each with its owner.

One module decides (`bin/myprs/ready.py`), on the head, with seven points. (1) The private review read this
head and nothing of it is open or only in your checkout. (2) Every teammate comment answered and read. (3) Every
criterion met, none partly or missed (out of scope does not count). (4) Nothing to wait for. That is no wait mark
and the PR it builds on merged. (5) No question open to anyone (no source yet, the wait mark is point 4; "Questions
for others" adds its own). (6) Every required check green, not behind main, no conflict. (7) Nothing waits for your
call. The opened card's first part says "Ready" in green or "Not ready" in amber, then one row per point and an
Approval row. Each row has its name, mark, words and owner. The mark is green dot done, amber spinner while a
required check runs, amber dot to act, grey ring waiting. The sentence beside it says only what the rows do not. The
closed row and the menu-bar panel say "ready" or the first missing point. A point a session owns names that session
("Fixing #107"), never "Your move". The session told is the owner of the findings, comments, criteria, failing
checks and conflict. A session on a check wins for that check. PR Watch owns a rebase while Auto-rebase is on. It is
"you" only when no session is on it. An approval is not a point, because a push dismisses it and the teammates give
it again. Why: the maintainer, 2026-10-19: "the question is when
it is really ready, when there are no comments, no gaps, no dependencies, nothing to discuss with architect,
everything is green and it satisfies everything". And on #107's row "Your move · 1 failing check" while its fix
session worked, and #109's "Conflicts · Fri 20:40" with no owner. He said "a missing point a session owns is never
'Your move'". The plan said to also stop the check being "yours" whenever the session told is on any item of the PR.
The accepted picture (`~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png`, #194) keeps the check yours with a session on the findings
only. So a check is not yours when the readiness names a session as the owner of the first missing point.
Checklist: the maintainer, 2026-10-20, on #109: "plain text looks unfinished, not... neat", then "me too s3"
(`mockups/ready-lines`, S3). The checklist's code and styles grew the page: `dashboard_bytes` raised to 1124218.
The page's always-loaded code grew by the part (`ui/mineready/`) and the tour's example: `dashboard_bytes` raised
to 1095065.
Was: A My PRs card opens with "Ready" or "Not ready" and a checklist of its points, each with its mark and owner.
Then (2026-10-22) the checklist is gone. The card's fold lists only the points not green (the entry "A My PRs card
says Not ready · N left before merge"). ready.py still decides.
