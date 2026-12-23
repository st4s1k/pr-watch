---
name: your-own-prs-get-a-private-review-on-my-prs
date: 2026-10-01
section: product
state: in force
---

# Your own PRs get a private review on My PRs: nothing of it goes to GitHub

A rebase's push and its comment (by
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
Why: the maintainer asked for a private review view that posts nothing to GitHub so reviews do not look self-authored. Seeing fixed prompts show stale fixes without auto-push, they asked for neutral Copy as prompt text. Users' own sessions decide when to commit or push. They also prevented private PRs from blocking teammate reviews, included unreviewed PRs, and added an auto-review toggle beside auto-rebase.

Then (2026-12-23): a repo's Auto review switch and a repo review level of none apply only to others' PRs, never to your own. With Automatic review and Private review on, your own PRs review themselves in every watched repo. Only that PR's own switch turns it off. When automatic private review is off for a PR, the card does not blame the review. An app-opened draft then does not wait for a review that will not start. Why: on 2026-12-23, the maintainer settled that repo Auto review applies only to others' PRs and that their own PRs always auto-review.
