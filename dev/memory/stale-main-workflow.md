---
name: stale-main-workflow
description: "Stale main is a GitHub workflow check in the 5 team repos (required since 2026-10-01; test required in 4); the app guard was removed in v1.33.0"
metadata:
  type: project
---

On 2026-09-30 the maintainer decided the Stale-main guard is "unrelated to this app": a `Stale main` workflow
(.github/workflows/stale-main.yml, curl + jq, runs on each repo's own runner; every push to main re-marks all open
PRs, green ones too; each PR push marks that PR) was opened as PRs from branch `stale-main-check`:
jobs#63, web#145, api#187, shop#155, auth#209 (Acme, github.example.com). An admin
must make "Stale main" a required check.

**Why:** the maintainer: "it's unrelated to this app, create branches in each of acme repos with that workflow",
"you need a PR", then "queue top removal of this feature in the app ... after the branches are merged".

**Status 2026-10-01:** all 5 merged (11:41 local, approved by a teammate); the removal item was dropped into the inbox at the top. DevOps made "Stale main" required on main in all 5 repos (2026-10-01 13:12), and "test" required in shop, web, jobs and api (14:36). Not in auth: its CI is path-filtered, so a docs-only or api/-only PR would never get "test"; DevOps will require it once a job always reports "test". PR Size Labeler is not required. The removal was built 2026-10-01 on branch remove-stale-main-guard (the update releases the guard's standing holds once; a card shows the repo's red Stale main status as its own pill; amber in v1.33.0, red from the "behind main" item on).

**How to apply (done):** when those PRs are merged, drop `dev/specs/removeguard.item` into
`dev/inbox/` as `1-removeguard.item` (top of the queue: the maintainer's call, over the
size rule) and write its spec. Until then the app's guard stays. Related: [[queue-order]].
