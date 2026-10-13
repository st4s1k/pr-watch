# The Stale-main guard as a GitHub workflow, a required check

The maintainer: "can stale main be a github workflow yaml instead of a part of this app?", then: "it should trigger on
every main change, not only on pushes to the branch, even if it's green, but main changed because someone merged,
it needs to trigger".

## The workflow (a template pr-watch ships, e.g. `workflows/stale-main.yml` + a small script it runs)
- Triggers: `push` to the default branch (every merge or direct push: re-evaluate ALL open PRs into it, also the
  green ones); `pull_request` opened / synchronize / reopened / ready_for_review (that PR); `workflow_run` or
  `check_suite` completed for a PR (that PR: its checks may now have run on the latest main); `workflow_dispatch`.
- For each PR: the same rule as the guard today (bin/watch-prs.py's stale-main logic: did the PR's checks run on the
  current main, via the merge commit the checks ran on and its first parent; conflicts). It sets one commit status
  (or check run) on the PR's head, context "Stale main": red "main moved to abc1234; checks ran on def5678: update
  the branch" / red "conflicts with main" / green "checks ran on main abc1234". Re-running CI alone does not clear it
  (GitHub reuses the old merge commit): the text says to update the branch.
- Permissions: `statuses: write` (or `checks: write`), `pull-requests: read`, `contents: read`; GITHUB_TOKEN only; no
  secrets; ubuntu runner; works on GitHub Enterprise (the host in `repo.host`).
- Concurrency: one run per repo for push-to-main (cancel-in-progress), one per PR otherwise.
- It only blocks a merge when branch protection makes "Stale main" required: the template's header says so and names
  GitHub's built-in alternative ("Require branches to be up to date before merging": stricter, forces an update).

## pr-watch
- Settings → per repo: "Stale-main check on GitHub": whether the repo has the workflow (the file on the default
  branch) and whether "Stale main" is a required check (branch protection read; "unknown" without admin rights);
  **Copy the workflow** (the YAML to the clipboard) and a one-line how-to (add it in a PR, ask an admin to make it
  required).
- A repo with the workflow and the check required: pr-watch's own guard steps aside there (no holds, the switch
  says "on GitHub: the Stale main check"); workflow present but not required: the guard keeps holding, and Settings
  says the check does not block yet. Without the workflow: as today.
- The guard's rule lives once: the workflow's script and the watcher share the same function (the script is
  generated from / imports the same module, or a test proves both give the same answer on the fixture cases).
- Tests (fake gh; no real Actions): the script on push-to-main marks every open PR (green ones too) red; a PR whose
  checks ran on the new main → green; conflicts → red; re-run on the old merge commit stays red; the guard steps
  aside only with the check required; Copy gives valid YAML (parsed) with the triggers above.
- DECISIONS: "The Stale-main guard can live on GitHub" with the maintainer's words; README/docs: a short section.
