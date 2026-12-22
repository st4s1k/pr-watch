---
name: what-a-pr-needs-to-merge-is-prws-in-prw-merge-prw
date: 2026-10-29
section: how-we-build
state: in force
---

# What a PR needs to merge is prw's, in `prw-merge` (prw, 2026-10-30).

Ask for reviewers: once per PR, when prw
first sees it with nobody asked (GitHub asked no person and no person reviewed). With no reviewer group set, it asks one
person who reviewed the repo's PRs merged in the last 30 days, in turn by login. It covers a PR that PR Watch's
session built, a subtask's too. After a push,
whoever's last review (a verdict or a comment) is of an earlier head is asked again, once per push. This holds when
none of their comments waits for your answer. Never a bot, you or a draft. Check failing: a required check that is red
runs again once at each head (`gh run rerun --failed`). If it is still red at the next check, the check session (kind
check, pr-check) starts in the PR's worktree. Its words are `prw check-staged` (pushed like any fix) and `prw
check-call` (your call). If the base branch's own checks are red, the PR is not blamed. Nothing runs again and no
session starts. Waits: `prw wait <repo> <pr> <who> <what> [--link <url>] [--story]` holds the merge of a PR and the
PRs of yours built on it. With `--story` it holds the whole ticket. `prw wait <repo> <pr> --after <pr>` holds it until
that PR merged. `prw unwait` and `POST /api/waits/set|clear|after/clear` take them off. Merging is the app's, with
`auto_merge.on` (off until set) and the card's switch (`prw switch <repo#pr> auto_merge on|off`). It merges when the
PR is approved, every required check green, nothing open, no wait, no change asked, and not built on another open PR.
Then it runs `gh pr merge --<method> --match-head-commit <the head it read>`. GitHub's refusal is kept. The PR is
Merge refused with GitHub's words on its card. It is tried again once at the next check, and a new head starts again
(Then of 2026-11-16 below). The merged list: `POST
/api/merged/remove|clear` take PRs off the page. `/branch|branches` delete the head branch on GitHub (never from the
phone), unless an open PR is based on it or opened from it.
Why: the item "What prw does to a PR" part 4, after the maintainer approved larger items without intermediate releases on 2026-10-30. On 2026-10-29 orders #170 waited with nobody asked. The old merge's parts were spread over `bin/reviewask/`, `failingchecks/`,
`checksession/`, `mainred/`, `waits/`, `automerge/` and `merged/`. Known gap: a push that only rebased also asks
again.
Then (2026-11-15): the check session's call shows plainly, and you can try it again. `prw-merge` keeps each rerun with
its time and who ran it. The card shows the rerun line and the check session with its kept screen. Its call row
says "The check session could not fix <check>" with the session's reason, as the old app did. A conflict session's
call gets the same row. The call row has the press "Try the fix again". It moves the PR from Your call to Check
failing, and the ended check session is taken up again in its own conversation. This is the one exception to "once
per head and check", and it never runs by itself. Sometimes the check session's call is the PR's only cause, and
that check is now green at the head. Then the app takes the PR out of Your call, to where the picture says.
Why: on 2026-11-14 #214 showed only a red test and Re-run. PR Watch had rerun it, and its check session had named a
cause outside the repo. The maintainer asked for a way to fix failed tests beyond a bare rerun, and approved all three parts on 2026-11-15.
Then (2026-11-15 00:38): every step after one that is not done shows its default wait, such as "after the push". It
keeps no fact from before, because that fact is stale. While the check session fixes, Fix is the live step and Push
and Merge wait. The maintainer asked for this on the picture of the card.
Then (2026-11-16 13:09): this entry follows "Merge only into main" again. A refused merge is tried again once at the
next check, and a new head starts again. After the second refusal at one head the card is yours, with GitHub's words
and "Try the merge again". A head the app just pushed waits for its own checks and approval before a merge. Was: no
try again, so orders#207 stayed in Merge refused with no way out. The app had tried the merge in the second of its
own rebase push. The maintainer picked retrying once per head (`[waits-for-your-call-3]`) and wants one coherent app.
Then (2026-12-22): Ask for reviewers covers only a PR that PR Watch's session built. Why: the code always did, two
other decisions say so, and a PR made by hand may not be ready for others.
