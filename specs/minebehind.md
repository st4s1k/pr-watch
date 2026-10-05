# My PRs: a PR behind main says so, with a prompt to rebase

The maintainer, on billing#65's My PRs card (2026-10-01): "no action I can take here from UI" (its private
review said "the branch is behind main ... rebase and push", the card had nothing to act on), then "only prompts ...
or at least a message visible in UI red or something saying to rebase stale main something, invent". The same day a
session asked to rebase did it on the Mac and never pushed; the "Stale main" check stayed red ("why not triggered?").

Nothing goes to GitHub (the My PRs rule): no update-branch call, only a line and a prompt.

Build (after "Remove the Stale-main guard from the app", which keeps the "Stale main" status read for other cards):
- Data: own PRs (`mine` in dashboard/server.py) get the same check read as the other cards (the "Stale main"
  status with the CI checks) and `mergeable`. Behind main: its "Stale main" status fails, or, in a repo without that
  workflow, main's head is not in the branch (compare main...head, behind_by > 0; one call per own PR, kept per
  head and main sha).
- Card: a red line under the status line, before the findings:
  "Behind main (a718468): rebase on main and force-push, so the checks run on it." ("Stale main" links to its run
  when there is one.) With conflicts: "Conflicts with main: rebase on main, fix them and force-push."
  Then **Copy as prompt** with the robot icon, as the findings have.
- The prompt, for a session already open in that repo (no repo, PR or branch line, as the findings' prompts):
  "This branch is behind main (main is at a718468). Fetch, rebase it on origin/main, fix any conflicts, run the
  tests, then push with git push --force-with-lease. Check that the PR on GitHub shows the new head."
  Unlike the findings' prompts ("do not push"), this one pushes: a rebase only on the Mac changes nothing on GitHub.
- The line goes at the next read once the branch has main's head; a pushed head shows "Pushed since the review"
  as today.
- The other cards too: the "Stale main" pill turns red (it was amber since the guard's removal). The maintainer:
  "why not red? dev ops made this check merge blocking". It stays apart from "CI red": its own pill and reason
  ("Author must update the branch: main moved"), not counted as CI red, and reviews still never wait for it. Fix the
  CHANGELOG/README/tour words that say amber.
- A check's pill opens what GitHub's Details opens for that check, nothing else (the maintainer: "badges reflect CI
  checks and when I click on them it is the same as if I was clicking details in github"). Keep the Stale main
  pill's link as it is; DECISIONS.md gets that rule.
- Not in this item: other red CI checks on My PRs cards.
- DECISIONS.md, under the My PRs rule: "A My PRs card that needs work on the branch gives a line and a prompt, never
  a change on GitHub." Why: the maintainer chose "only prompts" over an Update branch button.
- Tests: fake gh own PR with a failing "Stale main" status shows the line and the prompt (with --force-with-lease);
  a repo without the workflow and behind_by > 0 shows it; an up-to-date PR shows none; conflicts show the conflicts
  text; the line stays inside the card at 1240 and 390 px; every theme's contrast; shoot.py look at both widths.
