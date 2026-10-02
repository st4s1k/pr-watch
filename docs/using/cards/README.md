# Cards

Each open PR is a card, in a band that says who has the next move. Read it to know what to do next on that PR,
without opening GitHub. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The PR column with background reviews on: Your turn with Go first and Queued, a review running, the author's turn with its pills](cards.png)

## The bands

From the top:

- **Your turn**: the PRs that wait for you, smallest first. One colour per card; the line under the title says why,
  and how long ago that happened (amber after 3 h).
- **Ready for your approval**: its review found nothing outstanding and Approve by itself is off. The card has
  **Approve**.
- **Reviewing now**: a review pass runs: its step (**4/6 Find**), since when, and what it waits for.
- **Author's turn**: waiting for the author: a change request, a red check, conflicts, or nothing new since your last
  look.
- **Quiet**, folded: approved by you, or drafts.
- **Not reviewed**, folded: a rule in ⚙ Settings leaves them out. Never hidden.

## A card

- The repo, then the title: a click opens the PR on GitHub. Its number, its author.
- The sentence that says why it is here ("James Okafor replied · 48 min"), or "as of 14:01" when GitHub could not be
  read.
- The pills, then the review's state ("review: auto", "review: next in the background").

## Its pills

Each pill is one fact about the PR. A pill with ↗ opens what GitHub opens for it.

- **A failing check**, named as on GitHub (**test**, **PR Size Labeler**). Red: GitHub requires it, so it blocks the
  merge, and the card says *"Author must fix: test red"*. Amber: not required; the PR stays where it was. A click
  opens what GitHub's **Details** opens. Past 3: **+2 more**, its names on hover.
- **Stale main**, red: the repo's own Stale main check says the branch must take main's newest commits. The card
  says *"Author must update the branch: main moved"*. It is the repo's workflow, not pr-watch's: pr-watch holds no
  PR, and reviews never wait for it.
- **Changes requested**: a change request on GitHub; a click opens it.
- **Conflicts**, red: the branch conflicts with main.
- **Checks running**: its checks still run; a click opens them.
- **→ release** (the base branch's name): the PR goes into another branch than main.
- **Comments only** or **Not reviewed**: a rule in ⚙ Settings sets what a review may do on it; its reason on hover.

## Its buttons

- **Review now**, on a card in Your turn: reviews it in the background now. It goes ahead of the PRs that only came
  in (several: in the order you press them) and starts at once when no other review runs. It runs at any hour. With
  nothing new since its last pass, or over the size or the daily limit, it does not start, and the card says why at
  once. On a Comments only PR it reads **Review now · comments only**.
- **Queued**: the card waits for the review you asked for; the line under it says when it starts ("Review queued ·
  2nd · starts after api #209", or "Review starting…").
- **Go first**, on a card already queued: sends it to the front of the [Review queue](../review-queue/README.md).
  The review that runs goes on.
- **Approve**, on a card in Ready for your approval: posts your approval, only at the head its review checked. A new
  push takes it away.
- **Open terminal**, while its review runs in the background (on the Mac only): shows that Claude session in the page.
  Type into it, answer its questions; Esc and Tab go to the session; Close leaves it running.
- **Stop**: ends the review pass now; its claim and lock come off.
- **Close**: closes a finished review's window, kept open for questions.

The tooltip of a background review has `tmux -L pr-watch attach -t pr-watch-web-77`, which opens it in a terminal.
More: [Reviews → Background review sessions](../../reviews/README.md#background-review-sessions).
