# Settings → Automation

What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand. Back to
[Configuration](../README.md) or the [README](../../../README.md). The same switches show on **My tickets** (the
flow at its top) and on **My PRs** (the flow under its summary line): one state in two places. Their numbers and
lists stay in [Reviews](../reviews/README.md), [My PRs](../my-prs/README.md) and [Tickets](../tickets/README.md).

Open it with ⚙, or the link `#settings/automation`. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change Approve when nothing is outstanding, Suggest how to resolve conflicts and Look into failing checks per repo or
author.

![Settings, Automation](settings-automation.png)

Three groups: **Your tickets**, **Your PRs** and **Teammates' PRs**.

## Your tickets

### Plan by itself

A To Do ticket of yours in an active sprint, which nobody is on and nothing blocks, gets PR Watch's session by itself, inside the working hours: it reads the ticket and writes a plan. It uses your Claude plan. Off: only **Start** plans a ticket. The same switch as **Plan** in the flow at the top of **My tickets**.

Key `tickets.auto_plan`, default `false`.

### Build by itself

A plan that is ready is built without your **Build it**: the change, a test per criterion and a PR, inside the working hours. A ticket you claimed waits for you. Off: the row waits for your **Build it**. The same switch as **Build** in the flow at the top of **My tickets**.

Key `tickets.auto_build`, default `false`.

### In Progress when it starts

Once PR Watch's session on a ticket starts, by your **Start** or by **Plan**, the next check moves the ticket from To
Do to In Progress in Jira. Your team then sees it taken. It moves only a ticket in To Do, once per start: **Build
it**, **Stop** and **Resume** move nothing. A subtask that waits moves when its own session starts. When Jira does
not answer, the Errors panel says so and the next check tries again. Off: PR Watch never moves a ticket.

Key `tickets.in_progress_at_start`, default `true`.

### Ask for reviewers

At the check after PR Watch's session opens its PR, GitHub has asked its code owners. When it asked nobody and
nobody reviewed the PR yet, PR Watch asks one person who reviewed the repo's PRs merged in the last 30 days. They take
turns by login, so the next PR asks the next one. Never a bot, never you. One line in Activity says whom it asked. When
GitHub refuses, the Errors panel says so and the next check asks again. Off: nobody is asked.

Key `tickets.ask_reviewers`, default `true`.

### Finish in Jira

After PR Watch's session opens its PR, it keeps one status comment on the story in Jira and edits it as the work goes.
Once the PR merges, PR Watch tells the session. It makes the PR's description true, writes what QA can test in the
**For QA** part of the comment (or "No" and why, for test code, build or docs), and moves the ticket by Jira's own
steps: a subtask to Closed, a story to Ready to Test when QA has something, else to Closed. Then it says done, and the
row says "Closed in Jira · nothing for QA" or "Ready to Test in Jira". The session stays open until then, and the
story's next subtask waits for it. A session that has not said done two hours after the word is one error in the
Errors panel. A status Jira does not offer is a question on the ticket's card. Off: the session writes nothing to Jira
after the merge, no status comment included.

Key `tickets.finish_in_jira`, default `true`.

## Your PRs

### Private review

Your own PRs get their private review by themselves: a new PR, a push, an edit of the title or description. Off:
none starts by itself and the ones in the queue leave it; **Review now** on a My PRs card still runs one. Automatic
review off stops these too. The same switch is Review, in the flow under the My PRs title, and in the menu-bar
panel. More in [My PRs](../../using/my-prs/README.md#the-private-review).

Key `auto_review.mine.on`, default `true`.

### Fix

Each of your PRs gets its own **Auto-fix** switch; with it on, the PR's findings, teammates' comments and failing checks go to its session to fix ([My PRs → Auto-fix](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). Off: no Auto-fix switches, and nothing goes to your sessions by itself; on again, each PR's is as you left it. The same switch as **Fix** in My PRs' flow.

Key `auto_fix.on`, default `true`.

### New PRs start with Fix on

Each new PR of yours gets its own **Auto-fix** on the moment PR Watch first sees it, at a check: its findings,
comments and failing checks go to its session by themselves, and with its **Auto-push** (on unless you turn it off)
the fixes are pushed once all is settled ([My PRs → Auto-fix](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). A PR you turn
off on its card stays off. Off: a new PR's Auto-fix waits for you to turn it on. The PRs open when this version first
checks are not new: they keep what they had. **Enable Auto-fix** (`auto_fix.on`, Fix in My PRs' flow) is on by
default too.

Key `auto_fix.new_prs`, default `true`.

### Push the fixes

Each of your PRs with **Auto-fix** on gets its own **Auto-push** switch, on until you turn it off: the fixes go up once the review has read them. Off: no Auto-push switches, and the settled fixes stay staged for your push; on again, each PR's is as you left it. The same switch as **Push** in My PRs' flow.

Key `auto_push.on`, default `true`.

### Post every reply

Your session's reply to a teammate's comment it left as it is ("not changed") goes up on GitHub by itself, as a fix's
reply does with the PR's **Auto-push** on. It goes up after the push of the fixes, or at once when no push is due.
That comment then holds **Merge** until its author reads your reply: they reply, resolve the thread, or approve the
PR after it. The card says *"waits for lena to read your reply"*. An approving review's note holds nothing. Off: such
a reply waits for your **Post** on the card, and once posted the comment counts as answered.

Key `post_every_reply.on`, default `true`.

### Ask again after fixes

When a push to a PR of yours loses someone's approval or change request, PR Watch asks them to review again on
GitHub. It asks once per push, and only after their comments on the PR are answered. Lost reads as Merge reads it:
their review is of an earlier commit with other changes, or GitHub dismissed it. A push that only rebased (`git
range-diff` "=") loses nothing, so nobody is asked, unless the repo dismisses approvals on a push. Never a bot,
never you, never on a draft. One GitHub refuses (no longer a collaborator) is not asked again for that push. Each ask is one line in
Activity: *"asked lena to review again: a push since their review"*. Off: nobody is asked again.

Key `ask_again.on`, default `true`.

### Rebase when main moves

A PR of yours that falls behind main is rebased on main and pushed by itself, at each check, so its checks run on
today's main. The cost: every push reruns CI, and where the repo dismisses approvals on push, it drops them. Skips
show in red on its My PRs card. The same switch sits at the right of the My PRs title; it is one for every repo.
More in [My PRs](../../using/my-prs/README.md#auto-rebase).

Key `auto_rebase.on`, default `false`.

### Solve conflicts by itself

A PR of yours in conflict with main goes to its session to rebase, fix the conflicts and push, as **Solve** on its
card does, once per main and PR head. With nobody of yours on the ticket, PR Watch's own session takes it. Its review
follows the push. Auto-rebase's skip for that conflict then tells the session no line of its own: Solve's message
says it. Off: a conflict waits for your **Solve**.

Key `solve_conflicts.on`, default `true`.

### Merge when approved

Each PR of yours into main is merged by itself at a check, once a person approved this commit, every check is green and nothing is open on its card (findings, comments, your calls). A PR into another branch is never merged. How it merges is **Merge my PRs with**, in [My PRs](../my-prs/README.md). Off: nothing is merged by itself; you merge on GitHub. The same switch as **Merge** in My PRs' flow.

Key `auto_merge.on`, default `false`.

## Teammates' PRs

### Automatic review

A Claude Code session reviews new events by itself: a new PR, a push, a reply. Off: PRs are reviewed only when you
ask, so no session starts by itself and no usage, and Review now still runs one at the level set below. A rule that gives Full
review or Comments only still starts its PRs: the switch is the lowest rule for everyone
([Rules](../repos-and-rules/README.md#rules)). To stop every review, use Shut down or Manual. A pass already
running finishes (Stop on its card ends it). The switch is also on the dashboard and in the menu-bar panel.

Key `auto_review.enabled`, default `true`.

### Approve when nothing is outstanding

Only for PRs that get Full review: by default reviews leave comments only. Off (manual approve): you stay the
one who signs off. A review that finds nothing says "ready for approval", and the card waits under Ready for your
approval with **Approve**, which approves only the head that was reviewed. On (auto approve): the review approves by
itself.

Key `auto_approve`, default `false`.

### Suggest how to resolve conflicts

A PR in conflict with main gets one comment: per file, what each side changed and a suggested resolution, with a
snippet; the author decides. Your own PRs get it on their My PRs card, nothing on GitHub. When main moves, pr-watch
tries each open PR's merge into main itself, in its own clone, at no usage; only a PR in conflict gets a short pass
(the review queue's, after the full reviews), once per conflict: main moving again with the same conflict starts
nothing. No lock, approval or change request. The comment is replaced when the conflicting files change, and deleted
when the conflict is gone. It counts toward the daily limit; the size limit counts only the PR's diff in the
conflicting files. A Not reviewed PR gets nothing.

Key `suggest_conflicts`, default `true`; rules may set it per repo or author.

### Look into failing checks

A PR whose required check fails gets a short pass that reads the failed job's log, its attempts on the same commit
and main's last runs of the same workflow, and says per check what failed, why (the PR, a flaky test, or infra: the
runner, the network, a service) and a suggested fix, with a snippet when the fix is in the code; the author decides.
A check GitHub does not require gets no pass, and a pass never suggests splitting the PR. Others' PRs: a "Failing
checks" section in the PR's triage note, one fold per check, or one comment of its own while the PR has none; a check
that turns green leaves it, and it goes when none is left. Your own PRs: under the check on their My PRs card,
nothing on GitHub. Once per failing check and head, counted toward the daily limit; it waits after the full reviews
of its queue. A Not reviewed PR gets nothing.

Key `investigate_checks`, default `true`; rules may set it per repo or author.
