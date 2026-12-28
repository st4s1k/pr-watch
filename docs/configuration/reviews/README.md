# Settings › Reviews

What a review may do, its switches, and its limits; plan use is in the docked **Usage** panel (**Usage** button on the right rail or **View › Show Usage**). Back to
[Configuration](../README.md) or the [README](../../../README.md). How reviews run:
[Reviews with Claude Code](../../reviews/README.md).

Open Settings with the gear in the top bar and pick **Reviews**. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change **What a review may do**, **Approve when clear**, **Suggest conflict fixes**, and **Look into failing checks** per repo or author.

![Settings, Reviews](settings-reviews.png)

### Review switches

| Switch | Where | Key and default | What it does |
| --- | --- | --- | --- |
| **Auto review** | Top of Reviews | `auto_review.on` (`true`) | Reviews new PRs, pushes, and replies by itself. Off, a PR waits for **Review now**. [A rule you wrote](../repos-and-rules/README.md#rules) or the PR's own **Auto review** switch still wins. |
| **Approve when clear** | Top of Reviews | `auto_approve.on` (`false`) | For **Full review** PRs. On approves by itself when clear; off shows **Approve** on the card. |
| **Suggest conflict fixes** | **Advanced** fold | `suggest_conflicts.on` (`true`) | Posts one comment on teammates' conflicting PRs with a suggested resolution. |
| **Look into failing checks** | **Advanced** fold | `investigate_checks.on` (`true`) | Investigates failing required checks on teammates' PRs. Your own PRs skip this pass: a required check is run again once and then gets its own session, whatever this switch says. |

### What a review may do

An approval is your choice: by default a review leaves comments only. **Comments only** (the default): the
review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request.
**Full review**: comments, the short lock while it reviews, and its verdict; choose it here, or in a rule for a repo
or a person. **Not reviewed**: no review by itself and no Review requested card; the PR shows folded under Not reviewed. Review now on it runs Comments only.
The list has these three choices.

Key `review_level`, default `comments` (`full`, `comments` or `none`). Rule: Full review, Comments only or Not reviewed.
Only when you ask (`ask`) is the **Auto review** switch off here; a rule may answer it too.

### Auto review up to (lines)

Keeps big PRs for you to read first. A bigger one gets no review by itself. Review now refuses it and says why, such
as "1200 lines is over the limit of 800 lines". Empty: no limit.

Key `auto_review.max_lines`, default `null` (no limit). Rule: a whole number of 1 or more, or empty for no limit.

### Auto reviews per day

Keeps reviews inside your usage plan. Every pass that starts counts. That is a teammate's review, a private review, a conflict pass, a failing-check pass
and Review now. At the limit the queued ones wait until midnight, and Review now is refused. Empty: no limit. When Auto review comes back on, or the daily limit lifts, the PRs waiting in
Review requested are queued at once.

Key `auto_review.max_per_day`, default `null` (no limit). Rule: a whole number of 1 or more, or empty for no limit.

### Wait while the author answers (min)

Under the **Advanced** fold. Saves usage while an author works through your comments: their changes get one review, not three. A review waits
only while some of your comments are still unanswered and the author did something in the last few minutes. It
starts once all are answered, after this long with nothing new, or at 3 times this long at most. A new PR, or a
push with none of your comments open, starts at once; so does Review now. Your own PRs' private reviews wait the
same way until you stop pushing. `0`: never wait.

Key `auto_review.quiet_minutes`, default `5`. Rule: a whole number of minutes, 0 or more.

### Goes first after waiting

Under the **Advanced** fold. So a big PR is not kept waiting by smaller ones: once it has waited this long it goes ahead, oldest first; the
others go smallest first. Its wait counts only while it could start (not outside the working hours, not while it
waits for its author). Off: always smallest first.

Key `auto_review.max_wait`, default `900` (15 min), in seconds; `0` is Off. Rule: at least 1 min, or Off.

### PR review workers

Under the **Advanced** fold. More workers mean more reviews run side by side, from 1 to 8. Each worker uses usage at the same time and covers one PR's whole review flow. A change applies at the next start, and running reviews are never stopped. You can also adjust workers with **−** and **+** on the Review queue heading. **My PRs workers** lives in [My PRs › Advanced](../my-prs/README.md#my-prs-workers).

Each pass works in its own job folder (`<state_dir>/jobs/<session>/`) and reads code with `pr-watch read code`. Passes do not touch your local repo folder.

Key `auto_review.at_once.prs`, default `1` (empty: 1). Rule: a whole number from 1 to 8.

### When every worker is busy

What a press does when it sends a PR to the front of a queue whose workers are all busy (**Review now**, **Go first**,
**Move up** to the top). **Ask each time** shows the question: pause the review that started by itself last and start
this one in its worker (it goes on next, in its own session, its work kept), add another worker and start it, or wait
at the front. **Pause the review that started by itself**, **Add another worker** and **Wait at the front** do that
without asking; the question's "Do this every time" sets them. Adding a worker past 4 still asks the workers' own
question, with what each review takes. Resume on a paused review waits for the next free worker.

Key `auto_review.when_busy`, default `ask`. Rule: Ask each time, Pause, Add another worker or Wait at the front.

### Review in the background

PR Watch starts each Claude Code or Antigravity review pass in `<state_dir>/jobs/<session>/`, one per worker, and reads code with `pr-watch read code`. Sessions run in PR Watch's own host (`pr-watch-session`), no tmux. The window
has a terminal for it. Needs Claude Code or Antigravity and the review skills. Off: no review starts by itself. Review now still starts one.

Key `auto_review.background`, default `true`.

### Time limit per pass (min)

Stops a pass that runs too long: its claim and its lock come off. A pass stopped here is tried once more; a second
stop is not.

Key `auto_review.session_minutes`, default `30`. Rule: a whole number of minutes, 1 or more.

### Open for questions (min)

After its pass a review session stays open this long, so you can ask it about what it found (its terminal on the
card), then closes. A private review of your own PR with no finding left open (none found, or each one fixed or
marked) has nothing to answer: it closes at once, and when you mark its last open finding. `0`: every one closes at
once.

Key `auto_review.stay_open_minutes`, default `30`. Rule: a whole number of minutes, 0 or more.

### Model per kind

Moved to [Settings › AI provider › Model per kind](../ai-provider/README.md#model-per-kind).
