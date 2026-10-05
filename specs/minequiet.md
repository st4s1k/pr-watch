# A private review waits until you stop pushing

The maintainer (2026-10-01), on billing #66 waiting 28 min: "this is waiting very long time". Behind it: four
private reviews of auth #211 in 15 minutes (pushes at 12:44, 12:50, 12:55, 12:59, 13:01Z): each push queued and ran
another, and each found the PR already moved on. Usage spent on heads nobody would act on.

Build:
- A private review (My PRs) that comes from a push waits until your pushes stop: it starts once
  `auto_review.quiet_minutes` (default 5) pass with no new push to that PR, or at 3 x quiet_minutes after the first
  push of the burst (the same clock the others' passes use when their author is busy, prwatch.quiet_until). 0: no wait.
- A push while a private review of that PR runs: the running one goes on (never stopped); one more waits for quiet.
- Review now on the card does not wait.
- The card says it: "waits until you stop pushing · starts 16:07" (the time it starts at the latest).
- Tests: three pushes 2 min apart: one private review, 5 min after the last; a push every minute for 20 min: one
  starts at 15 min; Review now does not wait; quiet_minutes 0: each push starts one as today.
