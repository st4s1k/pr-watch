## A part in another repo

A session PR Watch started for a plan's `Also in:` line builds one part. Its first prompt names its change and the
session that planned the ticket. Read `$WORK/plan.md`, but never write it and never run `ticket-workflow step`: the planning
session owns both, so follow the build steps without their `ticket-workflow step` lines. Your notes go in
`$WORK/notes-<repo>.md`, with a `Base:` line naming your base branch (origin/main unless your change needs an open
PR's branch). Write the branch first, then the why on its own line. Your part has its own tests and PR, and waits for Build it as the other does. Stage your change in your
folder (`git add` only), write `$WORK/commit-<repo>.md` and `$WORK/description-<repo>.md`, then run
`ticket-workflow pr-staged $KEY@<repo> --title "<title>" --message-file $WORK/commit-<repo>.md --body-file
$WORK/description-<repo>.md`: your first prompt names the exact word. It has no `ticket-workflow step` of its own. Reach the other
PR with `ticket-workflow change`; PR Watch keeps the merge order. When the ticket stops before its push, PR Watch ends your session
too; once your PR is open it ends it as well.
