---
name: a-review-and-your-session-settle-each-finding
date: 2026-10-06
section: product
state: in force
---

# A review and your session settle each finding together; the better fix wins, and the card ends clean.

The review
offers its best fix, checked to close the problem (its other instances, transactions at the same moment, retries,
ordering, the ticket's own promise). Self-end refuses a fix marked as only narrowing it. A fallback ("name it in the
CHANGELOG", "out of scope") goes only beside the full fix, with what it leaves open (bin/settle/bestfix.py). Your
session takes the fix, or answers with a better one or with evidence. It may read the code, run the tests, the ticket
and the reference repos first. The review checks that answer as it checked the code, and gives in only to evidence
(its fix is wrong, or outside the ticket). It records each round with one command, `settlefinding.py <repo> <pr> <id>
agreed|"not a problem"|"left as is"|round|repeated …` (bin/settle/, `<state_dir>/settle.json`). Each round must bring
something new. A position repeated, or 3 rounds with no agreement, make the finding "your call", both positions on the
card, one line each. The review's commands then refuse it and your session is told to leave it. You pick the review's
fix or your session's in the finding's box, or mark it. A pick is final, and your session is told to build it, also
with the PR's Auto-fix off, since a press is yours. A finding gone to you is never told to a session as work to do.
Agreed, your session builds it, runs the tests and stages it (no commit or push of its own; Auto-push, below). An
agreed snippet replaces the review's fix on the card. The review marks it fixed locally only after reading the staged
change. A round after "not a problem" takes that mark off again. A new review keeps only the debates of the findings
it still has (one fixed locally and found again starts over). A fallback taken is the mark Left as is, with what stays
open. It is settled, never fixed, never raised again. Under each finding: "debating · round 2", "agreed: <the fix> ·
your session builds it", "agreed: <the fix> · fixed, checked by the review", "agreed: not a problem (<why>)", "left as
is: <what stays open>", "your call", or "your mark: …". The card's first line says "all agreed · ready to push" once
nothing is open and a fix is staged for your push ("all agreed · PR Watch pushes it" with Auto-push on). A finding gone to you
ends it with the amber "needs your call" (below). A finding marked or gone to you waits for nobody's answer (no
"waiting for the review's answer", no "sent to").
A mark you set on the card is final (`markBy`). The review's commands refuse to change it, and pr-watch tells your
session (with the PR's Auto-fix on). The push stays yours, unless the PR's Auto-push is on (below).
Then (2026-11-18): a finding fixed locally that a later pass no longer finds is Done, when nothing is staged and no
session works on the PR (someone pushed the fix). The first line says "ready to push" only with a staged fix, and
"Not ready · 1 left" while a finding is fixed locally with nothing staged. Why: orders#224 sat 34 minutes in Fixing, its
fix already pushed.
Why: the maintainer (2026-10-06), on a critical finding "fixed" by one CHANGELOG line, the review's fallback. The
review then accepted it. The maintainer said "it is the reviewers job to present the best solution", "review and dev
session can debate btw", "they should compete for a better solution ... both have to agree in the end and there should
be no issue in UI in the end", then "yes". It replaces "the author's word wins" (a second no from your session made a
finding Not relevant, "author's call"). Before that: "in github I can answer in comments why something is irrelevant
... I want to connect My PR sessions to their development sessions where the debate can happen and settle, so that I
won't have to do it manually every time, only if I see it fit".
