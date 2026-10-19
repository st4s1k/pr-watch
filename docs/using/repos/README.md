# Repos

The repos you watch, how many PRs each has open, and whether Claude reviews them by itself.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Repos: api and web, their open PRs and their Auto review switch](repos.png)

In the side column, under the Review queue.

- **The name**: a click opens the repo on GitHub.
- **5 open**: its open PRs. "as of 14:01" when GitHub could not be read for it; a red **!** names the error on hover,
  and that repo comes first.
- **Auto review** on the **Repos** heading: automatic review for all repos, in the same column and words as each
  repo's own. Claude reviews new PRs and pushes in the background; its hover says today's count (**3 of 20 today**
  with a daily limit, **waits until 08:00** outside the working hours). Off: no review starts by itself, and each
  repo's switch below is greyed and disabled, keeping its own position; on again, they are as they were. Settings →
  Repos & rules greys them the same way. More:
  [Reviews → On, off, or limited](../../reviews/README.md#automatic-review-on-off-or-limited).
- **Auto review** on a repo's line: automatic review for this repo alone. Off, its PRs leave the review queue at once
  (a running pass goes on); **Review now** on a card still works.
- Its **?** says what the switch does on and off, and its default (on).
- **Auto-rebase** has no switch here: the one at the right of the My PRs title is for every repo, as it rebases only
  your own PRs. [More](../my-prs/README.md#auto-rebase).
- On a repo's tab only that repo shows.

## Main's CI

The dot before each repo's name is main's own checks, on its newest commit:

- **Dim green**: they passed. A click opens the commit's checks on GitHub.
- **Red, with a halo**: one failed. Its hover says since when and which: *"main red since 14:02 · build
  (ubuntu-latest) failed"*. A click opens the failing check's page.
- **Blue**: they still run. A click opens the commit's checks, to watch them run.
- **A grey ring**: not read yet, or main has no checks. A click opens nothing.

Dependabot's jobs and the Stale main check do not count: a failed Dependabot job never turns the dot red.

On a phone, a tap shows what the dot means, and a second tap opens its page. When a read of GitHub
fails, the dot keeps its last colour and its words say when it was last read.

Two notifications follow main, by the Notifications switch. *"trading: main went red"* says the check and the time.
*"trading: main is green again"* says how long it was red. None come while checks run, for a grey dot, or when a run
again fails again.

Add, remove or rename repos, and add a whole team's repos at once with a team preset: ⚙ Settings →
[Repos & rules](../../configuration/repos-and-rules/README.md).
