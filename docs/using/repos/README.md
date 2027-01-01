# Repos

The repos you watch and whether PR Watch reviews them automatically with Claude Code or Antigravity.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Repos: All repos, then api and web, each with its chat button and Auto review switch](repos.png)

**Repos**, a button on the right bar, opens it, with **Add repo** and **All repos**.

- **The name**: a click filters by that repo; **All repos** shows every repo.
- **The status dot** shows `main`'s checks. Green means passed, blue means running, red means failed or a read error, and a grey ring means not read yet or no checks. Hover to see what happened, or click a coloured dot to open its checks on GitHub.
- **Auto review** on the **Repos** heading: automatic review for all repos, in the same column and words as each
  repo's own. Your configured AI provider (Claude Code or Antigravity) reviews new PRs and pushes in the background. Off: no review starts by itself,
  unless [a rule you wrote](../../configuration/repos-and-rules/README.md#rules) or the PR's own switch says so. Each
  repo's switch below is greyed and disabled, keeping its own position; on again, they are as they were. Settings →
  Repos & rules greys them the same way. More:
  [Reviews → On, off, or limited](../../reviews/README.md#auto-review-on-off-or-limited).
- **Auto review** on a repo's line: automatic review for others' PRs in this repo alone (your own PRs still get automatic private reviews). Off, others' PRs in this repo leave the review queue at once
  (a running pass goes on); **Review now** on a card still works.
- **Auto-rebase** has no switch here: the one in Settings › **My PRs** is for every repo, as it rebases only
  your own PRs. [More](../my-prs/README.md#auto-rebase).

Add, remove or rename repos, and add a whole team's repos at once with a team preset: ⚙ Settings →
[Repos & rules](../../configuration/repos-and-rules/README.md).
