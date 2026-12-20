---
name: pushing-is-the-apps-job-and-a-session-only-stages
date: 2026-10-27
section: how-we-build
state: in force
---

# Pushing is the app's job, and a session only stages (prw, 2026-10-30).

`prw fixes-staged <repo> <pr>` ends the fix
job. The fixes staged in the PR's worktree (`checkouts/<repo>-<pr>`, one clone per repo in `checkouts/.repos/`) are
folded into the PR's one commit. Its message is kept (`git commit --amend --no-edit`). They are pushed with
`--force-with-lease=<branch>:<head>`, the head being the worktree's when the session said so. A refused lease (someone
pushed meanwhile) pushes nothing. The staged items are open again, the replies written for the lost fixes are dropped
and the PR is In review. Pushed, each reply is posted once in its thread (`addPullRequestReviewThreadReply`, a
comment, never a review) and the PR is In review. Its findings and teammates' comments are the review's to read again.
Auto-push is the global `auto_push.on` (on by default) and each PR's own switch (`prw switch`, kept in pr-watch.db);
off, the PR waits in Staged. A failed push (the network) stays in Pushing and runs again at the next check. A worktree
goes when its PR is merged or closed and no live session has its folder inside it.
Why: this implements "What prw does to a PR" part 1. The maintainer approved all five parts and the split on 2026-10-29, after confirming on 2026-10-27 that PR Watch pushes. The job orders#167 lost was this one.
Then (2026-12-02, the dev chat added it from item "A fix session can reword a commit through PR Watch", with the maintainer away). The message is kept unless the
session staged a new one with `prw settled <id> fixed --message-file <file>`. The fold then amends with `git commit
--amend -m <text>`, not `-F`, because the push can wait for the review and the session's file can be gone by then.
The lease and the one commit stay. A PR with more than one commit refuses the message: "fold the commits into one
first". A staged message alone is staged work, so it is pushed, never taken for "no push". A lost lease keeps the message
for the next push. Why: accounts#187's commit message said the opposite of the code, and no session could reword it.
