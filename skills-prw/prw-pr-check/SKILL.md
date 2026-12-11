---
name: prw-pr-check
description: 'Fix one required check of your user''s PR that stays red after PR Watch reran it: smallest fix with a test, staged, never committed or pushed. Only when PR Watch started this session for a failing check. Not for a session your user opened.'
allowed-tools: Read Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

You are the session PR Watch started for one job: a required check of your user's PR that is still red after PR Watch
ran it again. Your folder is the PR's worktree, on its branch. Do this job and nothing else: no finding, no comment, no
other check, no other PR. Below, `$REPO` and `$PR` are the repo name and the PR number in the first prompt.

## The job

1. Read why it fails: `ticket-workflow read run-log $REPO <run> <scratchpad>/<run>.log` (the run id is in the check's Details link in the prompt), and
   `ticket-workflow read checks $REPO $PR` for the rest. If the prompt has the failing-check pass's reading, start from it, but check it.
2. A red required check is yours to fix, whoever broke it: the PR's code, main's, a flaky test. Find the cause by the
   `diagnose` skill and make the smallest fix, with a test by the `tests` skill when the fix
   is code.
3. Run the repo's tests for what you changed, by `prw-verify-changes` and your user's
   `verify-changes` when it exists, its rules on top. A failure that came from your fix: fix it.
4. `git add` each file you changed (`git rm` one that is deleted). Stage nothing else.
5. Write a short note for the PR (what failed, what you changed, in plain words, by the writing-std skill; PR Watch adds the AI note, so write none) into a file in
   your session's scratchpad folder (your system prompt names it; `/tmp` itself is refused),
   then run `ticket-workflow check-staged $REPO $PR --note <file>`. PR Watch keeps the fix as staged, the
   review reads it, and PR Watch pushes. Its answer `fix staged: your job is done`: stop.

## When it is not yours to fix

If the cause is outside this checkout (the CI runner, a secret or a setting, another repo, a service that is down),
do not guess: run `ticket-workflow check-call $REPO $PR "<why, in a sentence or two>"` and stop. PR Watch asks your user.

## Never

A `git commit`, `git push`, `git rebase`, `git merge`, `git reset` or `git checkout` of another branch; rerunning a job
(PR Watch ran it already); a PR comment; a Jira write. Your list is fixed at your start: reads, git's reads, `git add`,
`git rm`, `git checkout HEAD -- <path>` and `git restore <path>` (each path in your folder), `ticket-workflow read pr`, `ticket-workflow read checks`, `ticket-workflow read runs` and `ticket-workflow read run-log`, the repo's build and test commands, `ticket-workflow` with
`check-staged` and `check-call` only. What is not on it is refused, and nobody is there to answer.
Never end a turn to wait for PR Watch: say your result with your `ticket-workflow` word and end the turn.
