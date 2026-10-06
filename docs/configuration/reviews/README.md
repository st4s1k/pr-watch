# Settings → Reviews

What a review does by itself, and how much of your Claude plan it may use. Back to
[Configuration](../README.md) or the [README](../../../README.md). How reviews run:
[Reviews with Claude Code](../../reviews/README.md).

Open it with ⚙, or the link `#settings/reviews`. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change Auto approve, Suggest how to resolve conflicts and What a review may do per repo or author.

![Settings, Reviews](settings-reviews.png)

### Automatic review

A Claude Code session reviews new events by itself: a new PR, a push, a reply. Off: you only get notified, and no
session is woken, so no usage. A pass already running finishes (Stop on its card ends it). The switch is also on
the dashboard and in the menu-bar panel.

Key `auto_review.enabled`, default `true`.

### Auto approve when nothing is outstanding

Off (manual approve): you stay the one who signs off. A review that finds nothing says "ready for approval", and
the card waits under Ready for your approval with **Approve**, which approves only the head that was reviewed. On
(auto approve): the review approves by itself.

Key `auto_approve`, default `false`.

### Suggest how to resolve conflicts with main

A PR in conflict with main gets one comment: per file, what each side changed and a suggested resolution, with a
snippet; the author decides. Your own PRs get it on their My PRs card, nothing on GitHub. When main moves, pr-watch
tries each open PR's merge into main itself, in its own clone, at no usage; only a PR in conflict gets a short pass
(the review queue's, after the full reviews), once per conflict: main moving again with the same conflict starts
nothing. No lock, approval or change request. The comment is replaced when the conflicting files change, and deleted
when the conflict is gone. It counts toward the daily limit; the size limit counts only the PR's diff in the
conflicting files. A Not reviewed PR gets nothing.

Key `suggest_conflicts`, default `true`; rules may set it per repo or author.

### Auto-rebase my PRs when main moves

A PR of yours that falls behind main is rebased on main and pushed by itself, at each check, so its checks run on
today's main. The cost: every push reruns CI, and where the repo dismisses approvals on push, it drops them. Skips
show in red on its My PRs card. The same switch sits next to the My PRs title; it is one for every repo. More in
[My PRs](../../using/my-prs/README.md#auto-rebase).

Key `auto_rebase.on`, default `false`.

### Auto-review my PRs

Your own PRs get their private review by themselves: a new PR, a push, an edit of the title or description. Off:
none starts by itself and the ones in the queue leave it; **Review now** on a My PRs card still runs one. Automatic
review off stops these too. The same switch sits next to the My PRs title, and in the menu-bar panel. More in
[My PRs](../../using/my-prs/README.md#the-private-review).

Key `auto_review.mine.on`, default `true`.

### What a review may do

For PRs you may not approve, or do not want reviewed. **Full review**: comments, the short lock while it reviews,
and its verdict. **Comments only**: the review holds the merge while it runs (its lock), then leaves only
comments: never an approval or a change request. **Not reviewed**: no review and no Your turn card; the PR shows folded under Not reviewed.
The list's Default says which: "Default (Full review)".

Key `review_level`, default `full` (`full`, `comments` or `none`). Rule: Full review, Comments only or Not reviewed.

### Auto review up to (lines)

Keeps big PRs for you to look at first: a bigger one only notifies. Empty: no limit.

Key `auto_review.max_lines`, default `null` (no limit). Rule: a whole number of 1 or more, or empty for no limit.

### Auto reviews per day

Keeps automatic review inside your usage plan: after this many in a day, events only notify until tomorrow. Review
now counts too. Empty: no limit.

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
other. Each worker uses usage at the same time; the Mac runs one Claude session per worker. A higher number asks
first ("Add another PR-review worker?"); after a yes it stays quiet for 1 day, then 1 week, then 4 weeks (kept in
the state folder, `at-once.json`). Past 4 it asks every time, and says what each review of that queue took on this
Mac: the average memory of its last 10 reviews, at their peak ("not known yet" with fewer than 3). A change applies
at the next start: a review that runs is never stopped. Also with ▲ ▼ on the Review queue's head.

Each pass works in a worktree of its own of pr-watch's copy (`<state_dir>/checkouts/.passes/<repo>-<PR>`), removed
when its window closes. A repo with its own local folder takes one pass at a time there: pr-watch adds nothing to
your repos.

Key `auto_review.at_once.prs`, default `1` (empty: 1). Rule: a whole number from 1 to 8.

Key `auto_review.at_once.mine`, default `1` (empty: 1). Rule: a whole number from 1 to 8.

### Review in the background

The watcher starts the Claude Code session itself, in tmux, one per worker, as set above, in the repo's local folder (a repo's
⋯ in Repos & rules) or in a copy it keeps. The dashboard has a terminal for it. Needs tmux, Claude Code and the
review skills. Off: a session you open yourself follows the events.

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

### Open a channel for findings by itself

A private review of your PR that leaves open findings opens its channel by itself, and the review joins it to
answer. With a PR's own **Auto-fix** on (its card's switch, there while **Enable Auto-fix** next to the **My PRs**
title is on, on a card with open findings or with its own on), pr-watch tells the Claude session open on the PR's branch each new finding, and it fixes them (and
stages them, never a commit or a push); off, nothing is sent by itself and **Send to channel** on a finding tells it.
Off: **Open channel** on the card, as before. More in [My PRs](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr).

Key `auto_review.open_channel`, default `true`. Enable Auto-fix is `auto_fix.on`, default `false`; each PR's own
Auto-fix is kept in the state folder (`autofix.json`), off by default.

### Channel closes after (h)

A channel (opened by itself, or with **Open channel** on a My PRs card) lets the session that fixes your PR ask the
review about its findings, and the review stays open to answer. The channel closes after this many hours with no new message (also with **Close** on
the card, when the PR is merged or closed, or when no finding is left open), and the review's session closes with it.

Key `auto_review.channel_hours`, default `24`. Rule: a whole number of hours, 1 or more.

### Model per review

Which Claude model and effort each kind of session runs with, a row each: full review of others' PRs, their recheck,
your first private review (and Review now's full one), your private recheck, the description-only pass, the conflict
pass and the channel session. Model: Opus, Sonnet or Default (what Claude Code uses when you open it). Effort: Default,
or Low to Max. Each Default says what it is, as Claude Code picks it: "Default (Opus 5.5)" (the env `ANTHROPIC_MODEL`,
else `model` in Claude Code's settings.json, else the model a background session of PR Watch ran on), "Default
(high)" (the env `CLAUDE_CODE_EFFORT_LEVEL`, else `effortLevel`), "Default (Claude Code's)" when PR Watch cannot
tell; read as Settings opens. Opus or a higher effort finds more in large or tricky code; Sonnet or a lower effort
uses less of your plan.

- Defaults: Opus everywhere, Claude Code's effort; **your private recheck on Sonnet**, a trial: a miss there is cheap
  and visible (the next pass reads that code again). Its row says so, with a link to Activity's numbers of the week.
- A recheck that self-start turns into a full review (most of the PR changed, a merge commit) keeps the recheck's
  model: the kind is decided as the session starts.
- Each session's model shows on its card and in Sessions; Activity has a line per kind and model for the week.

Key `auto_review.models.<kind>` = `{"model", "effort"}`, kinds `full`, `recheck`, `mine_first`, `mine_recheck`,
`description`, `conflict`, `channel`; default Opus (Sonnet for `mine_recheck`) and Claude Code's effort. Rules: model
opus, sonnet or default; effort default, low, medium, high, xhigh or max. An empty value is its default. Save keeps
each kind's value, as every setting keeps its default once saved.

The older single keys, which Settings no longer shows, are still read until the first Save: set, each is every kind's
default, which Save then keeps per kind. A value that is none of their choices is dropped on Save.

Key `auto_review.model`, default `""` (none: the defaults above): sonnet or opus.

Key `auto_review.effort`, default `""` (none: Claude Code's own): low, medium, high, xhigh or max.
