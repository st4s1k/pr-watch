# Every failing check is a pill: red when required, amber when not

The maintainer (2026-10-01): "CI red should ignore PR size labeler, its non blocking", then "badges reflect CI checks
and when I click on them it is the same as if I was clicking details in github", then "which means we can display all
the checks that fail, even those non required, but with another color, not red".

Seen: auth#210 sat under "Author must fix: CI red" with only "PR Size Labeler" failing (not required); its tests passed.
In auth the only required check is "Stale main" (GraphQL `isRequired(pullRequestNumber:)` on the PR's
statusCheckRollup contexts; readable without admin).

Build:
- Data: per PR, the head's checks from GraphQL statusCheckRollup contexts (CheckRun: name, conclusion, detailsUrl,
  isRequired(pullRequestNumber: N); StatusContext: context, state, targetUrl, isRequired), in place of (or beside)
  the workflow runs read today (`runs_of`/`ci_of` in dashboard/server.py). One query per PR, as the runs read is now.
- Card: one pill per failing check, named as on GitHub ("test", "labeler", "Stale main"), its click = the check's
  Details on GitHub (detailsUrl / targetUrl), nothing else. Required: red. Not required: amber. Several: required
  first; more than 3 fold into "+2 more" with the rest on hover.
- Turn: only a failing required check makes "Author must fix: <check> red"; a failing check that is not required
  leaves the PR where it would be (Your turn when it is), with its amber pill. Stale main keeps its own reason
  ("Author must update the branch: main moved").
- Running checks: one muted "checks running" as today; green: nothing.
- The review's "red already when it posts" step and every other place that decides "CI red" use the same rule
  (required only), and name the check.
- `NOT_CI` (Slack notifications) goes: a failing notify check is an amber pill like any other.
- Tour: the card stop says red blocks the merge, amber does not.
- DECISIONS.md: "A check's pill is red when GitHub requires it, amber when not; its click is GitHub's Details.
  Only a red one makes Author must fix." Why: the maintainer's words above.
- Tests (fake gh): labeler failing, not required: amber pill, Your turn; test failing and required: red pill,
  Author must fix; both: red first; the pill's link is the check's detailsUrl; a status context (Stale main) required
  and failing: red with its own reason.
