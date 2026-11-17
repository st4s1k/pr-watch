---
name: a-private-review-after-a-push-waits-until-you-stop
date: 2026-10-01
section: product
state: in force
---

# A private review after a push waits until you stop pushing

. The wait is `quiet_minutes` with no new push, at most
3 × `quiet_minutes` after the first. A running one goes on. Review now does not wait. With 0 there is no wait.
Why: the maintainer, on a PR waiting 28 min: "this is waiting very long time". Behind it, four private reviews of one
PR in 15 minutes, one per push, each on a head already left behind.
