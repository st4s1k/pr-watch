# Settings → Reviews

What a review may do, its limits, and the model per kind; plan use is in the Usage window (**View › Show Usage**). The switches that start a review are in [Automation](../automation/README.md). Back to
[Configuration](../README.md) or the [README](../../../README.md). How reviews run:
[Reviews with Claude Code](../../reviews/README.md).

Open Settings with the gear in the top bar and pick **Reviews**. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change What a review may do per repo or author, and the Automation switches Approve when clear,
Suggest conflict fixes and Look into failing checks.

![Settings, Reviews](settings-reviews.png)

### What a review may do

An approval is your choice: by default a review leaves comments only. **Comments only** (the default): the
review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request.
**Full review**: comments, the short lock while it reviews, and its verdict; choose it here, or in a rule for a repo
or a person. **Not reviewed**: no review by itself and no Review requested card; the PR shows folded under Not reviewed. Review now on it runs Comments only.
The list has these three choices.

Key `review_level`, default `comments` (`full`, `comments` or `none`). Rule: Full review, Comments only or Not reviewed.
Only when you ask (`ask`) is the Automatic review switch (in [Automation](../automation/README.md)) off here; a rule may answer it too.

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
raise asks first ("Add another PR-review worker?") and says how many reviews would run at the same time. A pick in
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

PR Watch starts the Claude Code or Antigravity session itself, one per worker, in the repo's local folder (set it behind
the repo's **Details** link in Repos & rules) or in a copy it keeps. Sessions run in PR Watch's own host (`pr-watch-session`), no tmux. The window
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

### Model per kind of session

Each provider keeps its own model and effort for every kind of session. Each row lists only the models and efforts that the row's provider can run. The provider comes from [Settings → AI provider](../ai-provider/README.md#sessions-run-on), or from a provider rule for that kind.

When you switch a kind to another provider, its saved values for the first provider stay. They return when you switch back.

Every kind has a default model and effort on each provider. Full reviews, private first reviews, and ticket planning use a strong model at high effort. Rechecks, conflict passes, answering your session, local work, and chats use a mid-tier model at medium effort. Fixes use a mid-tier model: `sonnet` at high effort on Claude Code, and medium effort on Antigravity. Building a ticket uses high effort. Failing-check passes use high effort on Claude Code, and `gemini-4-neon` at medium effort on Antigravity. Description-only passes use a light model at low effort.

- On Claude Code, defaults use `opus`, `sonnet`, and `haiku` at `high`, `medium`, or `low` effort.
- On Antigravity, defaults use `gemini-4-neon`, `gemini-4-hydrogen`, and `gemini-pro-orchestrator-neon` (for building a ticket).
- A recheck that turns into a full review keeps the recheck row's model and effort.
- **Chat (default for new chats)** is what a chat takes at its first start. A pick in the chat's message box then wins for that chat.
- **Fix** is for the sessions that fix your PRs.
- Each session's model shows on its card and in Sessions. Activity shows a line per kind and model for the week.

Key `auto_review.models.<provider>.<kind>` holds `{"model", "effort"}`. Providers are `claude` and `agy`. Kinds are `full`, `recheck`, `mine_first`, `mine_recheck`, `description`, `conflict`, `checks`, `channel`, `planning`, `building`, `local`, `chat`, and `fix`. Existing flat keys under `auto_review.models.<kind>` move to `auto_review.models.claude` once on save. An empty value falls back to that provider's default for the kind.

Key `auto_review.model`, default `""`, older single-model key kept for compatibility.

Key `auto_review.effort`, default `""`, older single-effort key kept for compatibility.
