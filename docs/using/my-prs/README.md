# My PRs

Your own open PRs in the watched repos, each with a private review: find what to fix before a colleague does.
Nothing of it goes to GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![My PRs: your own PR with two findings, each with Copy as prompt and its mark](my-prs.png)

The **My PRs** tab, after the repo tabs. Its count is the PRs with findings still open.

## A card

- One colour, on its left edge and in a word on its first line: amber **2 findings**, red **Behind main** or
  **Conflicts**, blue **Reviewing**, grey **Queued** or **Not reviewed yet**, green **Nothing found**.
- The ones that need you come first, open; the rest are one line each. A click on the first line (or its **›**)
  opens or folds a card; it stays so until the card's word changes.
- The line under **My PRs** counts them: *"2 need you · 1 reviewing · 1 queued · 2 clean"*.
- What the last push fixed and what is new: **Fixed since 1111111: 1** opens the list.

## The private review

- With automatic review on, every PR of yours is reviewed by itself (a draft too), and again after each push, once
  you stop pushing. It runs in the My PRs queue, its own number at once, within the size and daily limits.
- **Review now** runs one now; **Go first** moves one ahead of your others. **Stop** ends one that runs.
- Its session may only read GitHub (`gh pr view`, `diff`, `checks`) and writes only its findings. No lock, no
  comment, no approval, no status.

## Findings

- Per file: what is wrong, a small fix, a link to the line on GitHub. A long fix folds; **Show all** opens it.
- Mark each **Open**, **Done** or **Not relevant**.
- **Copy as prompt** on a finding, or **Copy all as prompt** for the open ones: a prompt for a coding assistant session
  already open in that repo. It fixes only that, adds or fixes the test, runs the tests, then commits and pushes: the
  next review reads GitHub, so a fix only on your Mac is one it cannot see.
- While findings are open the card ends with *"Fixed them? Commit and push: the next review starts by itself."*
  (with the repo's Auto review off: *"..., then Review now."*).

## Behind main, or conflicts

A branch behind main says so in red: *"Behind main (a718468): rebase on main and force-push, so the checks run on
it."* (the repo's Stale main check is red, or main's head is not in the branch), or *"Conflicts with main: ..."*.

- Its **Copy as prompt** rebases on `origin/main`, runs the tests and pushes with `git push --force-with-lease`.
- Nothing goes to GitHub from the page. The line goes at the next read once the branch has main's head.
