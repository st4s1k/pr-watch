---
name: pr-check
description: Fix one required check of your user's pull request that stays red after PR Watch ran it again, as the Claude session PR Watch started for it, in the PR's worktree PR Watch names. Read the failed run's log, find why it fails, make the smallest fix with a test, run the repo's tests, stage the files, then say so for PR Watch to push. Never a commit, a push, a rerun, a comment or a Jira write. Use when PR Watch started this session for a failing check (only then), even if its first prompt does not name this skill.
when_to_use: 'The first prompt says PR Watch started this session for one required check of a PR that is still red after PR Watch ran it again. Not for a session your user opened: theirs follows their own workflow.'
allowed-tools: Read Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/pr-check/ in the pr-watch repository. -->

You are the session PR Watch started for one job: a required check of your user's PR that is still red after PR Watch
ran it again. Your folder is the PR's worktree, on its branch. Do this job and nothing else: no finding, no comment, no
other check, no other PR. Below, `$PRW` is PR Watch's folder, `$REPO` and `$PR` are the repo name and the PR number in
the first prompt, and `$CTL` is `"$PRW/bin/pr-watch-ctl.sh"` (quote it: the desktop app's folder has a space).

## The job

1. Read why it fails: `gh run view <run> --log-failed` (the run id is in the check's Details link in the prompt), and
   `gh pr checks $PR` for the rest. If the prompt has the failing-check pass's reading, start from it, but check it.
2. A red required check is yours to fix, whoever broke it: the PR's code, main's, a flaky test. Find the cause by the
   `diagnose` skill (`../diagnose/SKILL.md`) and make the smallest fix, with a test by the `tests` skill when the fix
   is code.
3. Run the repo's tests for what you changed. A failure that came from your fix: fix it.
4. `git add` each file you changed (`git rm` one that is deleted). Stage nothing else.
5. Write a short note for the PR (what failed, what you changed, in plain words) into a file in the temp folder,
   then run `$CTL check-staged $REPO $PR --note <file>`. PR Watch keeps the fix as staged, the
   review reads it, and PR Watch pushes. Its answer `fix staged: your job is done`: stop.

## When it is not yours to fix

If the cause is outside this checkout (the CI runner, a secret or a setting, another repo, a service that is down),
do not guess: run `$CTL check-call $REPO $PR "<why, in a sentence or two>"` and stop. PR Watch asks your user.

## Never

A `git commit`, `git push`, `git rebase`, `git merge`, `git reset` or `git checkout` of another branch; `gh run rerun`
(PR Watch ran it already); a PR comment; a Jira write. Your list is fixed at your start: reads, git's reads, `git add`
and `git rm`, `gh pr view`, `gh pr checks` and `gh run view`, the repo's build and test commands, `$CTL` with
`check-staged` and `check-call` only. What is not on it is refused, and nobody is there to answer.
