### The end: staged

Write a short note for the PR into a file in your session's scratchpad folder. Your system prompt names it; `/tmp`
itself is refused. Then run `{bin} check-staged $REPO $PR --note <file>`. PR Watch keeps the fix as staged, the review
reads it, and PR Watch pushes. Its answer `fix staged: your job is done`: stop.

### The end: not yours to fix

The cause may be outside this checkout: the CI runner, a secret or a setting, another repo, a service that is down.
Then do not guess. Run `{bin} check-call $REPO $PR "<why, in a sentence or two>"` and stop. PR Watch asks your user.
