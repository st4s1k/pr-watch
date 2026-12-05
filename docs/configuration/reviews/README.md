# Settings → Reviews

What a review may do, its limits, and the model per kind; plan use is in Settings › Usage. The switches that start a review are in [Automation](../automation/README.md). Back to
[Configuration](../README.md) or the [README](../../../README.md). How reviews run:
[Reviews with Claude Code](../../reviews/README.md).

Open it with ⚙, or the link `#settings/reviews`. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change What a review may do per repo or author, and the Automation switches Approve when clear,
Suggest conflict fixes and Look into failing checks.

![Settings, Reviews](settings-reviews.png)

### What a review may do

An approval is your choice: by default a review leaves comments only. **Comments only** (the default): the
review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request.
**Full review**: comments, the short lock while it reviews, and its verdict; choose it here, or in a rule for a repo
or a person. **Not reviewed**: no review by itself and no Your turn card; the PR shows folded under Not reviewed. Review now on it runs Comments only.
The list's Default says which: "Default (Comments only)".

Key `review_level`, default `comments` (`full`, `comments` or `none`). Rule: Full review, Comments only or Not reviewed.
Only when you ask (`ask`) is the Automatic review switch (in [Automation](../automation/README.md)) off here; a rule may answer it too.

### Auto review up to (lines)

Keeps big PRs for you to read first. A bigger one gets no review by itself. Review now refuses it and says why, such
as "1200 lines is over the limit of 800 lines". Empty: no limit.

Key `auto_review.max_lines`, default `null` (no limit). Rule: a whole number of 1 or more, or empty for no limit.

### Auto reviews per day

Keeps reviews inside your usage plan. Every pass that starts counts. That is a teammate's review, a private review, a conflict pass, a failing-check pass
and Review now. At the limit the queued ones wait until midnight, and Review now is refused. Empty: no limit. When Auto review comes back on, or the daily limit lifts, the PRs waiting in Your
turn are queued at once.

Key `auto_review.max_per_day`, default `null` (no limit). Rule: a whole number of 1 or more, or empty for no limit.

### Wait while the author answers (min)

Saves usage while an author works through your comments: their changes get one review, not three. A review waits
only while some of your comments are still unanswered and the author did something in the last few minutes. It
starts once all are answered, after this long with nothing new, or at 3 times this long at most. A new PR, or a
push with none of your comments open, starts at once; so does Review now. Your own PRs' private reviews wait the
same way until you stop pushing. `0`: never wait.

Key `auto_review.quiet_minutes`, default `5`. Rule: a whole number of minutes, 0 or more.

### Goes first after waiting

So a big PR is not kept waiting by smaller ones: once it has waited this long it goes ahead, oldest first; the
others go smallest first. Its wait counts only while it could start (not outside the working hours, not while it
waits for its author). Off: always smallest first.

Key `auto_review.max_wait`, default `900` (15 min), in seconds; `0` is Off. Rule: at least 1 min, or Off.

### PR review workers · My PRs workers

More workers, more reviews done in the same time: this many of each queue run side by side, 1 to 8. **PR reviews**
are other people's PRs, **My PRs** the private reviews of yours; each queue has its own, so neither waits for the
other. Each worker uses usage at the same time; a worker is one PR's whole review flow, not one session. A change applies
at the next start: a review that runs is never stopped. Also with − and + on the Review queue's head. There every
raise asks first ("Add another PR-review worker?") and says how many reviews would run at the same time. Save in
Settings raises without asking.

Each pass works in a worktree of its own of pr-watch's copy (`<state_dir>/checkouts/.passes/<repo>-<PR>`), removed
when its window closes. A repo with its own local folder takes one pass at a time there: pr-watch adds nothing to
your repos.

Key `auto_review.at_once.prs`, default `1` (empty: 1). Rule: a whole number from 1 to 8.

Key `auto_review.at_once.mine`, default `1` (empty: 1). Rule: a whole number from 1 to 8.

### When every worker is busy

What a press does when it sends a PR to the front of a queue whose workers are all busy (Go first, Review now, a
drag to the top, Resume on a paused review). **Ask each time** shows the question: pause the review that started by
itself last and start this one in its worker (it goes on next, in its own session, its work kept), add another
worker and start it, or wait at the front. **Pause the review that started by itself**, **Add another worker** and
**Wait at the front** do that without asking; the question's "Do this every time" sets them. Adding a worker past 4
still asks the workers' own question, with what each review takes.

Key `auto_review.when_busy`, default `ask`. Rule: Ask each time, Pause, Add another worker or Wait at the front.

### Review in the background

PR Watch starts the Claude Code session itself, one per worker, in the repo's local folder (click the
repo's row, its chevron, in Repos & rules) or in a copy it keeps. Sessions run in prw's own host, no tmux. The dashboard
has a terminal for it. Needs Claude Code and the review skills. Off: no review starts by itself. Review now still starts one.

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

### Model per kind of session

The model and effort lists follow the CLI picked in [Settings → AI provider](../ai-provider/README.md#sessions-run-on). On Claude Code they are Claude Code's `/model` list; on Antigravity they come from `agy models`, including Orchestrator (Neon) and Orchestrator (Carbon). Default is the picked CLI's own model and effort. A saved value that the picked CLI does not list stays saved and runs as Default until you change it or switch back.

Which Claude model and effort each kind of session runs with, a row each: full review of others' PRs, their recheck,
your first private review (and Review now's full one), your private recheck, the description-only pass, the conflict
pass, the failing-check pass, the session that answers yours (the review's session, reopened for a question your session asks), and PR Watch's own session on a ticket you start on My tickets, three rows ("Planning a ticket" until you press Build it, "Building a ticket" from then on, in the same conversation, and "Local work on a ticket" for the session that does a ticket's part by hand after its merge). Model: the five models Claude Code's `/model` lists, in its order: Default (recommended, what Claude Code uses when you open it), Opus, Fable, Sonnet and Haiku. The box says the name; the open list adds each one's version and line, as `/model` does ("Opus · Opus 5.5 · Best for everyday, complex tasks"). A version comes from the model a session PR Watch started on it ran with, else from Claude Code's own cache (`additionalModelOptionsCache` in its `.claude.json`), else from a table PR Watch ships with each release; never from the network. Default's line is the model Claude Code uses here (the env `ANTHROPIC_MODEL`, else `model` in its settings.json, else the model a background session of PR Watch ran on). Effort: Default,
or Low to Max. The effort's Default says what it is, as Claude Code picks it: "Default (Extra high)" (the env `CLAUDE_CODE_EFFORT_LEVEL`, else the row's model's own `modelSettings.<its id>.effortLevel`,
else `effortLevel`; it changes with the row's model), "Default (Claude Code's)" when PR Watch cannot tell; read as
Settings opens. Opus or a higher effort finds more in large or tricky code; Fable is the most capable for the hardest, longest tasks; Sonnet, Haiku or a lower effort
use less of your plan.

- Defaults: **Default for every kind**, model and effort. Each session runs as one you open in Claude Code would.
  Choose a model per kind to change it.
- A recheck that self-start turns into a full review (most of the PR changed, a merge commit) keeps the recheck's
  model: the kind is decided as the session starts.
- Each session's model shows on its card and in Sessions; Activity has a line per kind and model for the week.

Key `auto_review.models.<kind>` = `{"model", "effort"}`, kinds `full`, `recheck`, `mine_first`, `mine_recheck`,
`description`, `conflict`, `checks` (the failing-check pass), `channel` (the session that answers yours; its key kept from when it answered on a
channel), `planning` and `building` (PR Watch's own session on a ticket, before and after Build it; an older `implementing` is read as both until a Save writes the two); default Claude Code's own model and effort (`default`). Rules: model
default, opus, fable, sonnet or haiku; effort default, low, medium, high, xhigh or max. An empty value is its default. Save keeps
each kind's value, as every setting keeps its default once saved.

The older single keys, which Settings no longer shows, are still read until the first Save: set, each is every kind's
default, which Save then keeps per kind. A value that is none of their choices is dropped on Save.

Key `auto_review.model`, default `""` (none: the defaults above): sonnet or opus.

Key `auto_review.effort`, default `""` (none: Claude Code's own): low, medium, high, xhigh or max.
