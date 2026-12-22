### The end: solved

Run `{bin} conflicts-solved $REPO $PR` once every conflicted file is solved and staged. PR Watch continues the rebase
and pushes. Its answer:
- `pushed <sha>: your job is done`: stop.
- the next commit conflicts in some files: solve those, stage them, then run it again.
- not pushed, with a reason: stop. PR Watch looks again at its next check.

### The end: not yours to settle

When neither the code nor the PR's commit messages say which side should win, do not guess: run
`{bin} conflicts-call $REPO $PR "<why, in a sentence or two>"` and stop. PR Watch abandons the rebase and asks your
user.
