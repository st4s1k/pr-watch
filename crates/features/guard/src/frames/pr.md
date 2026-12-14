### The PR

Your user's Build it, or Build by itself on, is their word to push your branch and open its PR, as a draft. No piece's
"only push when told to" holds it back. Stage the whole change (`git add`; nothing committed, no branch, no push).
Write the commit message to `$WORK/commit.md` and the description to `$WORK/description.md`. Then run
`{bin} pr-staged $KEY --title "<title>" --message-file $WORK/commit.md --body-file $WORK/description.md`. PR Watch
makes the branch named after the key from your base. It commits with your message in one commit, pushes it and
opens the PR as a draft. PR Watch reviews it privately and marks it ready on GitHub once nothing is left. It moves the step to `pr` itself: `step $KEY pr` is refused while no
PR is open, so never say it. A word that answers "Stop:" (exit 3) pushed nothing. A second word opens no second PR.
PR Watch lets go of the branch, so its fix session can take it. Then, with Finish in Jira on (the first prompt
says), wait until PR Watch tells you the PR is ready for review on GitHub. Only then post the story's status comment, or edit it if another session posted it: read
`{own}/references/status-and-merge.md`.
