# How do I…

The common tasks, each in a line or two, with a link to the page that tells the rest.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

## Checking

- **Check right now**: press **Check now**. A check that works says nothing; one that fails says why in the status bar.
  [More](../header/README.md#check-now-and-power)
- **Check more or less often**: open **Every** in the top bar. Pick **Manual** or 1 min to 1 hour.
  [More](../header/README.md#how-often-it-checks-the-picker)
- **Check slower at night**: open Settings › **General**, turn on **Working hours**, set their times, and pick how
  often inside and outside them. [More](../../configuration/checking/README.md)
- **Stop the PR checks for a while**: pick **Manual** in the same menu, so only **Check now** checks. Updates still
  run. [More](../header/README.md#how-often-it-checks-the-picker)
- **Turn the watcher off**: press the red power button, **Shut down**. No checks, reviews or updates run, even after
  a restart, until you press **Power on**. [More](../header/README.md#check-now-and-power)
- **Know when a repo does not read**: look at the dot before each repo in **Repos**. Red means `main`'s checks failed or the read failed.
  [More](../repos/README.md)

## Reviews

- **Review one PR now**: press **Review now** on its card. When every worker is busy, **Go first** puts it at the
  front. [More](../cards/README.md#its-buttons)
- **See what reviews next**: open the **Review queue** pane (**View › Show Review queue**). It shows the reviews that
  run, then the order of the next ones and why. [More](../review-queue/README.md)
- **Run more reviews at once**: press **+** or **−** on a queue's heading, for 1 to 8 workers. More workers use more
  of your plan. [More](../review-queue/README.md)
- **Choose what reviews next**: press **Move up** or **Move down** on a queued row.
  [More](../review-queue/README.md#your-own-order)
- **Watch a review that runs**: press **Open terminal** on the running review to open its screen in the **Sessions**
  pane. [More](../cards/README.md#its-buttons)
- **Conflicts with main**: your PR waits for **Solve** unless **Solve conflicts by itself** is turned on in Settings › **My PRs** (off by default); another person's gets a comment with
  a suggested resolution. [More](../../reviews/README.md#conflict-passes-a-suggested-resolution)
- **Failing checks**: nothing to do. A required check that fails gets a short pass that says why and suggests a fix.
  [More](../../reviews/README.md#failing-check-passes-what-failed-why-a-suggested-fix)

## Your PRs

- **Check your own PR against its ticket**: open **My PRs**. Its first private review checks each acceptance
  criterion of the ticket. [More](../my-prs/README.md#the-private-review)
- **Have PR Watch build a ticket of yours**: press **Start** on a ticket in **My tickets**, then **Build it** once
  its plan is ready, on its card there. [More](../README.md#what-you-see-first)
- **Get the findings into your session**: turn on **Auto-fix** in Settings › **My PRs**, then the card's **Auto-fix**.
  [More](../my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)
- **Ask the review about its findings**: reply in your coding session so its skill sends your question and brings back the answer. [More](../my-prs/README.md#your-session-and-the-review-a-thread-under-each-finding)
- **Hold the reviews of your own PRs**: turn off **Private review** in Settings › **My PRs**. **Review now** still runs one.
  [More](../my-prs/README.md#the-private-review)
- **See when your PR's checks fail or still run**: look on the PR row for **Check failed - \<name\>** or running required checks. Open **Not ready** in **Detail** for every failing check.
  [More](../my-prs/README.md#a-card)
- **See your teammates' comments on your PRs**: open its card on **My PRs** and their comments are rows of its **Not ready** fold.
  [More](../my-prs/README.md#your-teammates-comments)
- **See what merged today**: look at **Merged today**, in **PR reviews**. Yours are at the end of **My PRs**.
  [More](../cards/README.md#a-merged-pr)
- **Merge your PRs by themselves**: turn on **Auto-merge** in Settings › **My PRs**. A PR into main merges at a check
  once it is approved, current with main, green and with nothing open. [More](../my-prs/README.md#merge)
- **Keep your PRs on main**: turn on **Auto-rebase** in Settings › **My PRs**, or press **Rebase now** on
  a card. [More](../my-prs/README.md#auto-rebase)

## Settings

- **Set how PRs are reviewed per repo or author**: open ⚙ Settings → Repos & rules → **Rules**. The most specific
  rule wins. [More](../../configuration/repos-and-rules/README.md#rules)
- **Pick the model per kind of session**, chats and fixes too: open Settings › AI provider › **Model per kind**.
  [More](../../configuration/ai-provider/README.md#model-per-kind)
- **Change a setting**: open ⚙ **Settings**. It checks each field as you type. [More](../../configuration/README.md)
- **Use the keyboard**: **Cmd+R** checks now, **Cmd+Shift+P** searches everything, and **Cmd+Shift+F** searches PRs and
  tickets. **Cmd+F** finds in the current pane, **Ctrl+Tab** moves to the next tab, and **Cmd+1** to **Cmd+9** pick
  tabs. [All the keys](../../configuration/shortcuts/README.md)

## Logs and errors

- **Read the logs**: open **Logs**, a button at the bottom of the left bar. It holds **Events** and **Errors**;
  **Activity** is its own button there. [More](../logs/README.md)
- **See every session it started, and any rogue one**: open **Sessions**, a button at the bottom of the left bar. A rogue one is red, with
  **End it**. [More](../activity/README.md#sessions)
- **Report a PR Watch problem**: press **Report a bug** in **Errors**, or run `bin/ticket-workflow report "<what went wrong>"` from the app's `bin/` folder to add a Warning. [More](../errors/README.md)
