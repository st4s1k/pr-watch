---
name: a-debate-has-three-rounds-then-the-finding-is
date: 2026-11-06
section: how-we-build
state: in force
---

# A debate has three rounds, then the finding is yours (2026-11-06).

Your session's first answer to a finding opens the
debate; each later answer is a round. The third round without agreement, or a position the review hears again
(`prw review settle ... round|repeated`), sends the finding to Your call, with the reason on the card. Your session
answers it no more, and the review's verdicts refuse it; only your pick on the card settles it. The review's other
verdicts are agreed, not a problem and left as is. A finding whose fix only narrows the problem (`"closes": false`)
is refused by `self-end`, as the old app did. Why: the parity check found findings that stayed Debating for ever.
Then (2026-11-06, the dev chat added it from the old app, no new yes) your session's answer wakes the review. The old
app did this. `prw settled <id> no-change` on a finding sets a note that the answer is unread. The PR is then In review before Fixing.
A private pass is queued, and it names each Debating finding with the answer and asks for `prw review settle`.
The verdict takes the note away. So does the end of a pass that began after the answer. A pass that gives no verdict
is then not started again for the same answer. The fix session is not told a Debating finding. A PR with one is never
picked to merge. A card counts the review's unmarked findings, Debating included, as point 1 of the ready check. One
sent to you is point 7. The card then reads Not ready and its fold draws the finding with its mark box.
Why: orders#180's finding f3 sat in Debating for 39 minutes with no review, and its card said "Ready to merge".
Then (2026-11-11, a bug build, no new yes): a pass that agrees a finding and leaves it out of its findings file closes
it. The pass read the head and did not find it, so the fix is there. An agreed finding whose fix is still owed is named
again in the file (`earlier`) and stays open. `self-start` says so under its debating lines, and `self-end` names each
finding it still counts with its state. Why: orders#195's f5 was agreed as fixed in the head, and the PR went back to
Fixing for it (error e8efaf612ff9).
