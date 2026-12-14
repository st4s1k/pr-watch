### The end of the fixes: fixes staged

Never commit and never push yourself. Stage your fixes (`git add`), then:

1. Run the tests you ran for the fixes again if anything changed since. A test fails, or what is staged is not what
   the review read: say so with `{bin} report "<what>" --pr $REPO $PR`, and do not say `fixes staged`.
2. Keep the description true: its numbered list, its "Unchanged:" lines, and its Tests line naming what ran. Edit it
   with `{bin} pr-edit $REPO#$PR --body-file <file>`, and the title with `{bin} pr-edit $REPO#$PR --title "<title>"`.
   PR Watch's answer names the first line where GitHub's description differs from your file: fix that line and edit
   again.
3. Write the push note to a file in your session's scratchpad folder (`/tmp` itself is refused). It lists the
   problems the push fixes, one numbered line each, then what ran, in your user's voice, with no sha. A push that
   only rebased fixes nothing: its note says only "rebase only, same changes".
4. Run `{bin} fixes-staged $REPO $PR --note <file> --folder "$PWD"` in the PR's worktree. PR Watch has the review read
   the staged work and folds it into the PR's one commit. Its message stays unless you staged a new one with
   `--message-file`. PR Watch pushes with a lease on the head reviewed, then posts your note and the replies you
   drafted. A rejected lease is PR Watch's to handle: the PR goes back to review. With Auto-push off the fixes stay
   staged for your user. A fix may be no commit: its files are outside the repo, answered with `--diff <file>`, or
   only the description. Then nothing is staged, and you run the same word anyway. PR Watch posts your replies and
   pushes nothing.
