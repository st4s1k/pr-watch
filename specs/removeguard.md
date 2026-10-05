# Remove the Stale-main guard from the app

The maintainer: "can stale main be a github workflow yaml instead of a part of this app?", "it's unrelated to this
app, create branches in each of acme repos with that workflow", then "queue top removal of this feature in the app
... after the branches are merged". The "Stale main" workflow (.github/workflows/stale-main.yml) was merged into
billing#63, orders#145, trading#187, accounts#155, auth#209 on 2026-10-01; on the first push to main it marked the
open PRs red ("main moved to …: update this branch so the checks run on it").

Remove, everywhere:
- The guard itself: holds and releases (watch-prs.py block step, dismiss/hold code, hold notes, "noted in a comment"),
  the switches (header "Stale-main guard", per repo "Guard" in Repos, Settings, the setup page, team presets'
  `blocker`), Unblock, the hold pills and reasons ("Held: CI on old main", "Author must rebase: CI ran on old
  main" from the guard), the Manual/Shut down/Uninstall/guard-off prompts about holds, pr-watch-ctl's guard
  commands, notifications about holds, its error records, the tour's guard stop, its tests, README/docs, and the
  DECISIONS rules about the guard (replace with one: "The Stale-main check lives in each repo as a GitHub workflow,
  not in pr-watch", with the maintainer's words).
- Config: `blocker` keys are ignored and dropped on the next Save; presets' `blocker` ignored.
- One-time cleanup at the update: release this install's own standing holds (only the guard's own REQUEST_CHANGES,
  recognised by its marker/text as today's release does; never a real review), log each one, then never again.
- What stays: the card shows the repo's "Stale main" status when a PR has it: an amber "Stale main" pill (link to the
  run) and the reason "Author must update the branch: main moved", read from the PR's commit statuses with the CI
  checks; it is not counted as "CI red". Reviews never wait for it (as for CI).
- Tests: no guard code paths left (grep for blocker/hold/Unblock in the code and pages, except the cleanup and the
  migration); the one-time release with fake gh (only the guard's own reviews dismissed, once); a PR with a red
  "Stale main" status shows the amber pill and the update-the-branch reason, not CI red; old configs with blocker
  load and save without it.
