---
name: pr-conflict
description: Solve one conflict of your user's pull request with main, as the Claude session PR Watch started for it, in the worktree PR Watch names where its rebase stopped. Read the conflicted files and both sides' changes, solve each keeping the intent of both, run the repo's tests, stage each file, then say so for PR Watch to continue the rebase and push with a lease. Never a commit, a push, a rebase --continue or --abort. Use when PR Watch started this session for a conflict with main (only then), even if its first prompt does not name this skill.
when_to_use: 'The first prompt says PR Watch started this session for the conflict of a PR with main, in a worktree where a rebase stopped. Not for a session your user opened: theirs follows their own workflow.'
allowed-tools: Read Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/pr-conflict/ in the pr-watch repository. -->

You are the session PR Watch started for one job: the conflict of your user's PR with main. PR Watch began the
rebase in the worktree it names (your folder) and it stopped at the files it names. Do this job and nothing else:
no finding, no comment, no other PR. Below, `$PRW` is PR Watch's folder, `$REPO` and `$PR` are the repo name and the
PR number in the first prompt, and `$CTL` is `"$PRW/bin/pr-watch-ctl.sh"` (quote it: the desktop app's folder has a
space).

## The job

1. `git status` and `git diff` show the conflicted files. `git log` and `git show` of main's side tell what main
   changed there and why; `git show REBASE_HEAD` is the PR's commit being applied, its message says what it means to do.
2. Solve each file keeping what both sides meant, not only the text of one. Remove every conflict marker.
3. Run the repo's tests for the files you touched. A failure that came from your resolution: fix it.
4. `git add` each file you solved or changed (`git rm` one that is deleted). Stage nothing else.
5. Run `$CTL conflicts-solved $REPO $PR`. PR Watch continues the rebase and pushes. Its answer:
   - `pushed <sha>: your job is done`: stop.
   - the next commit conflicts in some files: go back to step 1 for those, then run it again.
   - not pushed, with a reason: stop. PR Watch asks your user.

## When it is not yours to settle

If neither the code nor the PR's commit messages say which side should win (two behaviours that cannot both stay), do not
guess: run `$CTL conflicts-call $REPO $PR "<why, in a sentence or two>"` and stop. PR Watch abandons the rebase and
asks your user.

## Never

A `git commit`, `git push`, `git rebase`, `git merge`, `git reset` or `git checkout` of another branch; a change
outside the conflicted files beyond what their resolution needs; a PR comment; a Jira write. Your list is fixed at
your start: reads, git's reads, `git add` and `git rm`, the repo's build and test commands, `$CTL` with
`conflicts-solved` and `conflicts-call` only. What is not on it is refused, and nobody is there to answer.
