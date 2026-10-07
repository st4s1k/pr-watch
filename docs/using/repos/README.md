# Repos

The repos you watch, how many PRs each has open, and whether Claude reviews them by itself.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Repos: api and web, their open PRs and their Auto review switch](repos.png)

In the side column, under the Review queue.

- **The name**: a click opens the repo on GitHub.
- **5 open**: its open PRs. "as of 14:01" when GitHub could not be read for it; a red **!** names the error on hover,
  and that repo comes first.
- **Auto review**: automatic review for this repo alone. Off, its PRs leave the review queue at once (a running pass
  goes on); **Review now** on a card still works. The **Automatic review** switch in the controls row turns all off.
- Its **?** says what the switch does on and off, and its default (on).
- **Auto-rebase** has no switch here: the one at the right of the My PRs title is for every repo, as it rebases only
  your own PRs. [More](../my-prs/README.md#auto-rebase).
- On a repo's tab only that repo shows.

Add, remove or rename repos, and add a whole team's repos at once with a team preset: ⚙ Settings →
[Repos & rules](../../configuration/repos-and-rules/README.md).
