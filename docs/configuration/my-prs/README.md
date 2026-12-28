# Settings › My PRs

Checkboxes, merge method, and workers for your own PRs (PR Watch Plus only). Back to [Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **My PRs**.

![Settings, My PRs](settings-my-prs.png)

## Everyday checkboxes

| Checkbox | Key and default | What it does |
| --- | --- | --- |
| **Private review** | `auto_review.mine.on` (`true`) | Reviews your own PRs locally on new PRs, pushes, and text edits. Off leaves only **Review now**. |
| **Auto-fix** | `auto_fix.on` (`false`) | Gives each PR its own **Auto-fix** switch to route findings, comments, and failing checks to its session. |
| **Auto-push** | `auto_push.on` (`false`) | Gives each PR its own **Auto-push** switch to commit and push settled fixes after review. |
| **Auto-rebase** | `auto_rebase.on` (`false`) | Rebases your behind PRs onto main and pushes during working hours ([My PRs](../../using/my-prs/README.md#auto-rebase)). |
| **Auto-merge** | `auto_merge.on` (`false`) | Merges ready PRs into main once approved, green, and clear of open items. Cannot be undone. |

Turning on **Auto-rebase** or **Auto-merge** asks first, because PR Watch then pushes or merges by itself; turning one off does not ask.

### Merge my PRs with

How **Auto-merge** merges a PR of yours into main once it is approved and green. **Squash** is the default and makes one commit of the PR. **Merge commit** and **Rebase** keep its commits. The repo must allow the method on GitHub ([My PRs › Merge](../../using/my-prs/README.md#merge)).

While **Auto-merge** is off, the method does nothing and you merge on GitHub.

Key `auto_merge.method`, default `squash`. Rule: Squash, Merge commit or Rebase.

## Advanced

Open the **Advanced** fold at the bottom of **My PRs** for workers, reviewers, replies, and conflicts.

### My PRs workers

How many private reviews of your PRs run side by side, from 1 to 8. Each worker covers one PR's whole review flow. Changes apply at the next start, and running reviews never stop.

Key `auto_review.at_once.mine`, default `1`. Rule: a whole number from 1 to 8.

### Ask for reviewers

Asks reviewers on a PR that a session of PR Watch built for a ticket. For a PR you made by hand, ask on its card, in **Reviewers**.

Once per PR, at the check after it is ready, PR Watch asks if GitHub asked nobody and nobody reviewed yet. It asks the repo's whole reviewer group, or the default group. With no group set, it asks one recent reviewer, in turn. Never on a draft, never a bot or you. **Groups ›** links to [Groups](../repos-and-rules/README.md#groups).

Key `tickets.ask_reviewers`, default `false`.

### Post every reply

Posts your session's "not changed" replies to teammate comments on GitHub automatically, after any fix push. That comment then holds **Merge** until its author reads your reply, resolves the thread, or approves. Off leaves those replies waiting for your **Post** on the card.

Key `post_every_reply.on`, default `false`.

### Ask again after fixes

When a push loses a reviewer's approval or change request, PR Watch asks them to review again once their comments are answered. Clean rebases that change no patch do not re-request unless the repo dismisses approvals on push. Never asks a bot, you, or on a draft.

Key `ask_again.on`, default `false`.

### Solve conflicts by itself

Starts a dedicated conflict session (`<ticket>-<repo>-<pr>-conflict`) when your PR conflicts with main, once per main and PR head. Previously solved conflicts replay without a session. If the session cannot pick a side, it sends the conflict to **Your call**. Off waits for your **Solve**.

Key `solve_conflicts.on`, default `false`.
