---
name: your-own-prs-get-a-private-review-on-my-prs
date: 2026-10-01
section: product
state: in force
---

# Your own PRs get a private review on My PRs: nothing of it goes to GitHub

. A rebase's push and its comment (by
Auto-rebase or Rebase now, below) are exceptions. So is your session's push of the settled fixes with Auto-push
(below). The review itself still posts nothing. No claim, lock, comment, approval or
status. Its session may only read GitHub. That means gh pr view/diff/checks/list, gh run view/list and git's reading
commands. No option of git that runs a command or writes a file is allowed. It writes only its findings into
`<state_dir>/self-review/`. It takes the same limits, in a queue of its own (My PRs, below). With automatic review
on and My PRs' Auto review on, every PR of yours is reviewed in private. My PRs' Auto review is next to the My PRs
title and is on unless turned off. Off, none starts by itself and the queued ones leave, and Review now still runs
one. A draft is reviewed too, and so are the ones open before this rule, once. Each PR is reviewed again after each
push. Copy as prompt gives the findings as text for a session already open in that repo. It has no repo, PR or
branch line, and no step before or after them (no fix, test, commit or push line). The card says, as a fact, that
the next review starts after a push.
Why: the maintainer: "a separate review page for the user itself, that won't display comments or status in the
GitHub PR ... otherwise it would look like the user is leaving themselves comments"; then "I've already pasted the
prompts into the session and fixed them, still shows old fixes" (the prompts said "do not push"); then "copy as
prompt shouldn't instruct to do anything dangerous, it's up to the individual user's session", "should be neutral
not commanding" (the prompts ended with commit and push). The line:
"I don't want my PR to block PR reviews by making them wait their turn". Every PR, not only one reviewed once:
"why are my PRs not being reviewed?" (three never had a private review). Its own switch: "need an autoreview
toggle near auto rebase for my prs".
