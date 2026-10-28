# How do I…

The common tasks, each in a line or two, with a link to the page that tells the rest.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

## Checking

- **Check right now**: press **Check now**. It says what it found, such as *"api #209: reply from james"* or
  *"nothing new"*. [More](../header/README.md#check-now-and-power)
- **Check more or less often**: open **1m between checks** in the header. Pick **manual**, 1 min to 1 hour, or your own
  interval. [More](../header/README.md#how-often-it-checks-the-picker)
- **Check slower at night**: in the same menu, turn on **Working hours**, set their times, and pick how often inside
  and outside them. [More](../header/README.md#how-often-it-checks-the-picker)
- **Stop the PR checks for a while**: pick **manual** in the same menu, so only **Check now** checks. Updates still
  run. [More](../header/README.md#how-often-it-checks-the-picker)
- **Turn the watcher off**: press the red power button, **Shut down**. No checks, reviews or updates run, even after
  a restart, until you press **Power on**. [More](../header/README.md#check-now-and-power)
- **Know when main breaks**: look at the dot before each repo in **Repos**. Red means a check on main failed, and you
  get a notification. [More](../repos/README.md#mains-ci)

## Reviews

- **Review one PR now**: press **Review now** on its card. When every worker is busy, **Go first** puts it at the
  front. [More](../cards/README.md#its-buttons)
- **See what reviews next**: open the **Review queue**, above Repos. It shows the reviews that run, then the order of
  the next ones and why. [More](../review-queue/README.md)
- **Run more reviews at once**: press **+** or **−** on a queue's heading, for 1 to 8 workers. More workers use more
  of your plan. [More](../review-queue/README.md)
- **Choose what reviews next**: drag a queued row by its handle (⋮⋮), or press **Move up** or **Move down**.
  [More](../review-queue/README.md#your-own-order)
- **Watch a review that runs**: press **Open terminal** in its card's **⋯** menu. [More](../cards/README.md#its-buttons)
- **Ask a finished review about what it found**: press **Reopen terminal** in its card's **⋯** menu. Its session
  opens again, with its memory. [More](../cards/README.md#its-buttons)
- **Conflicts with main**: nothing to do. Your PR gets its own conflict session; another person's gets a comment with
  a suggested resolution. [More](../../reviews/README.md#conflict-passes-a-suggested-resolution)
- **Failing checks**: nothing to do. A required check that fails gets a short pass that says why and suggests a fix.
  [More](../../reviews/README.md#failing-check-passes-what-failed-why-a-suggested-fix)

## Your PRs

- **Check your own PR against its ticket**: open **My PRs**. Its first private review checks each acceptance
  criterion of the ticket. [More](../my-prs/README.md#the-private-review)
- **Have PR Watch build a ticket of yours**: press **Start** on a ticket in **My tickets**, then **Build it** once
  its plan is ready, in the ticket's chat on **My PRs**. [More](../README.md#what-you-see-first)
- **Get the findings into your session**: turn on **Fix** under the **My PRs** title, then the card's **Auto-fix**.
  [More](../my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)
- **Ask the review about its findings**: your session runs `pr-watch-ctl.sh reply <repo> <pr> <id> "<text>"`, and
  the answer comes back to it. [More](../my-prs/README.md#your-session-and-the-review-a-thread-under-each-finding)
- **Hold the reviews of your own PRs**: turn off **Review** under the **My PRs** title. **Review now** still runs one.
  [More](../my-prs/README.md#the-private-review)
- **See when your PR's checks fail or still run**: open its card on **My PRs** and look at **Checks**.
  [More](../my-prs/README.md#a-card)
- **See your teammates' comments on your PRs**: open its card on **My PRs** and their comments are rows of its **Not ready** fold.
  [More](../my-prs/README.md#your-teammates-comments)
- **See what merged today**: look at **Merged today**, at the end of **All**. Yours are at the end of **My PRs**.
  [More](../cards/README.md#a-merged-pr)
- **Merge your PRs by themselves**: turn on **Merge** under the **My PRs** title. A PR into main merges at a check
  once it is approved, current with main, green and with nothing open. [More](../my-prs/README.md#merge)
- **Keep your PRs on main**: turn on **Auto-rebase** at the right of the **My PRs** title, or press **Rebase now** on
  a card. [More](../my-prs/README.md#auto-rebase)

## Settings

- **Set how PRs are reviewed per repo or author**: open ⚙ Settings → Repos & rules → **Rules**. The most specific
  rule wins. [More](../../configuration/repos-and-rules/README.md#rules)
- **Pick the model per kind of review**: open ⚙ Settings → Reviews → **Model per review**.
  [More](../../configuration/reviews/README.md#model-per-review)
- **Change a setting**: open ⚙ **Settings**. It checks each field as you type. [More](../../configuration/README.md)
- **Use the keyboard**: **⌘R** checks now, **⌘L** opens the logs, **⌘,** opens Settings.
  [All the keys](../../install/README.md#its-menus-and-keys)

## Logs and errors

- **Read the logs**: open **Logs**, at the top of the side column. It has **Events**, **Activity** and **Errors**.
  [More](../logs/README.md)
- **See every session it started, and any rogue one**: open **Sessions**, next to Activity. A rogue one is red, with
  **End it**. [More](../activity/README.md#sessions)
- **Report a PR Watch problem from any session**: run `pr-watch-ctl.sh report "<what went wrong>"`. It adds one
  warning to **Errors**. [More](../errors/README.md)
