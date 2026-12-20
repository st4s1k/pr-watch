---
name: messages-to-people-outside-the-team-carry-only
date: 2026-11-04
section: how-we-build
state: in force
---

# Messages to people outside the team carry only questions, with no recommended answer (2026-11-04).

In the skill
writing-std, "Questions for others" splits by reader. To people outside the team who decide (the architect,
Compliance), a message states the facts and the options and does not recommend. To the user, a session recommends as
before. The question file still keeps `pick` and `pickWhy` for the user to see, but they are not sent. This amends
"A question for someone else is kept in parts" (`:5364`), because the pick is kept in the file and not sent to
people outside the team. pr-implement stays as it is.
The learned rule "Only ask what the reader must decide" now says a message to the architect carries only questions.
What is undefined becomes a question. What is settled goes in the status comment or the PR. The message opens with
"N questions". ticket-workflow step 11 names `prw writing check` for every Jira comment.
The skill uses `git add -N` for a new file only before the branch has a PR. Once the PR is open, a new file is
staged normally. An intent-to-add file counts as uncommitted for `git status --porcelain --untracked-files=no`
(bin/rebase/localbranch.py:67, bin/fixmove.py:120). On a watched branch Auto-rebase would skip it and the
fixed-locally stash would fail. Then (2026-11-04), the maintainer told that session to use `git add -N` only before the PR opens.
The IDE trap ("The IDE can save a planted break back into the file") and the stacked-PR rule are taken in. Do not hold
a push because it may drop an approval on a stacked PR, because PR Watch asks the reviewer again ("Ask for
reviewers"). Why, on 2026-11-04, the maintainer asked sessions not to recommend answers to outside readers. Sessions should turn undefined points into questions instead of overloading colleagues with FYI notes. Approvals on non-main stacked branches do not matter because each PR merges and rebases in turn. The maintainer approved all of these rules on 2026-11-04.
