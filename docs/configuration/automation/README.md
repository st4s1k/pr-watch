# Settings → Automation

What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand. Back to
[Configuration](../README.md) or the [README](../../../README.md). The menu-bar panel has three switches:
**Automatic review**, **Notifications** and **Working hours**. A ticket's card on
**My tickets** has its own **Fully automatic**. Their numbers and lists stay in [Reviews](../reviews/README.md),
[My PRs](../my-prs/README.md) and [Tickets](../tickets/README.md).

Open Settings with the gear in the top bar and pick **Automation**. Rules in [Repos & rules](../repos-and-rules/README.md#rules)
change Approve when clear, Suggest conflict fixes and Look into failing checks per repo or
author.

![Settings, Automation](settings-automation.png)

Three groups: **Your tickets**, **Your PRs** and **Teammates' PRs**.

## Your tickets

### Plan by itself

A To Do ticket of yours in an active sprint, which nobody is on and nothing blocks, gets PR Watch's session by itself, inside the working hours: it reads the ticket and writes a plan. It uses your AI provider's plan. Off: only **Start** plans a ticket.

Key `tickets.auto_plan`, default `false`.

### Build by itself

A plan that is ready is built without your **Build it**: the change, a test per criterion and a PR, inside the working hours. A ticket you claimed waits for you. Off: the row waits for your **Build it**.

Key `tickets.auto_build`, default `false`.

### Fully automatic

The PRs of the tickets PR Watch starts get **Auto-fix** and **Auto-push** from their first push, and a fix session each. Every Jira move is also made without asking. Off: they wait for you in My PRs. A ticket's own **Fully automatic** switch on its card, or the pick you made in Start's dialog, wins over this one.

Key `tickets.auto_full`, default `false`.

### Finish in Jira

PR Watch opens the PR as a draft and marks it ready once its private review has nothing left. When the PR is ready, PR Watch posts one status comment on the story in Jira and keeps its facts true. The session adds
the words to it: what the story delivers and what differs from the ticket.
Once the PR merges, PR Watch tells the session. It makes the PR's description true. The session of the story's last
merge writes what QA can test in the **For QA** part of the comment, about every merged subtask (or "No" and why, for
test code, build or docs); an earlier session leaves For QA as it is. The note goes with its word that it is done
(`ticket-workflow step <KEY> done --words <file>`), which is refused while For QA says nothing yet. It moves nothing: the moves in Jira are
Settings › Tickets › **Jira moves**. A fix on a PR that is ready for review names the changed words too (`settled … --words <file>`, or
`--words none`). The session stays open until then, and the
story's next subtask waits for it. A session that has not said done two hours after the word is one error in the
Errors panel. Off: the session writes nothing to Jira
after the merge, no status comment included, and PR Watch does not change the status comment either.

The switch is under **Advanced**.

Key `tickets.finish_in_jira`, default `true`.

## Your PRs

### Ask for reviewers

Ticket PRs open as drafts, and Ask for reviewers skips drafts. At the check after PR Watch marks the PR ready, GitHub has asked its code owners. When it asked nobody and
nobody reviewed the PR yet, PR Watch asks reviewers. When the repo has a reviewer group (`reviewer_group`) or a default
group (`default_reviewer_group`) is set, PR Watch asks the whole group at once. With no group set, it asks one person
who reviewed the repo's PRs merged in the last 30 days, taking turns by login. Never a bot, never you. One line in
Activity says whom it asked. When GitHub refuses, the Errors panel says so and the next check asks again. Off: nobody
is asked.

The switch is under **Advanced**, with **Groups ›** to
[the groups](../repos-and-rules/README.md#groups).

Key `tickets.ask_reviewers`, default `true`.

### Private review

Your own PRs get their private review by themselves: a new PR, a push, an edit of the title or description. Off:
none starts by itself and the ones in the queue leave it; **Review now** on a My PRs card still runs one. Automatic
review off stops these too. More in [My PRs](../../using/my-prs/README.md#the-private-review).

Key `auto_review.mine.on`, default `true`.

### Auto-fix

Each of your PRs gets its own **Auto-fix** switch; with it on, the PR's findings, teammates' comments and failing checks go to its session to fix ([My PRs → Auto-fix](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). Off: no Auto-fix switches, and nothing goes to your sessions by itself; on again, each PR's is as you left it.

Key `auto_fix.on`, default `true`.

### Auto-push

Each of your PRs gets its own **Auto-push** switch, under **Auto-fix** in the vertical switch grid and off for a new PR unless its ticket was started **Fully automatic** (My tickets → Start): PR Watch pushes the fixes once your session said they are staged and the review has read them. It is greyed while the PR's Auto-fix is off. Off: no Auto-push switches, and the settled fixes stay staged for your push; on again, each PR's is as you left it.

Key `auto_push.on`, default `true`.

### Post every reply

Your session's reply to a teammate's comment it left as it is ("not changed") goes up on GitHub by itself, as a fix's
reply does with the PR's **Auto-push** on. It goes up after the push of the fixes, or at once when no push is due.
That comment then holds **Merge** until its author reads your reply: they reply, resolve the thread, or approve the
PR after it, or you mark the comment on the card. The card says *"waits for lena to read your reply"*. An approving
review's note holds nothing, and neither does a comment by a bot or by an account that is gone. Off: such a reply waits
for your **Post** on the card, and once posted the comment counts as answered. The hold is kept with the post: a reply
posted while the switch was off never holds, one posted while it was on still does once you switch it off.

The switch is under **Advanced**.

Key `post_every_reply.on`, default `true`.

### Ask again after fixes

When a push to a PR of yours loses someone's approval or change request, PR Watch asks them to review again on
GitHub. It asks once per push, and only after their comments on the PR are answered. Lost reads as Merge reads it:
their review is of an earlier commit with other changes, or GitHub dismissed it. A push that only rebased (`git
range-diff` "=") loses nothing, so nobody is asked, unless the repo dismisses approvals on a push. Never a bot,
never you, never on a draft. One GitHub refuses (no longer a collaborator) is not asked again for that push. Each ask is one line in
Activity: *"asked lena to review again: a push since their review"*. Off: nobody is asked again.

The switch is under **Advanced**.

Key `ask_again.on`, default `true`.

### Auto-rebase

A PR of yours that falls behind main is rebased on main and pushed by itself, at each check, so its checks run on
today's main. The cost: every push reruns CI, and where the repo dismisses approvals on push, it drops them. Skips
show in red on its My PRs card. It is one switch for every repo. A flip saves at once, with
no question.
More in [My PRs](../../using/my-prs/README.md#auto-rebase).

Key `auto_rebase.on`, default `false`.

### Solve conflicts by itself

A PR of yours in conflict with main gets its own conflict session, as **Solve** on its card does, once per main and PR
head. PR Watch rebases the PR in its own clone first; a conflict it has seen you solve before is replayed and pushed,
no session. Any other starts a session named `<ticket>-<repo>-<pr>-conflict` with the conflict as its one job: it solves
the files, stages them and says so, and PR Watch pushes with a lease. If it cannot tell which side should win, it gives
the conflict back as a call. Nothing is sent to a session that is working on something else. Off: a conflict waits for
your **Solve**.

The switch is under **Advanced**.

Key `solve_conflicts.on`, default `true`.

### Auto-merge

Each PR of yours into main is merged by itself at a check, once a person approved this commit, every check is green and nothing is open on its card (findings, comments, your calls). A PR into another branch is never merged. How it merges is **Merge my PRs with**, in [My PRs](../my-prs/README.md). A flip saves at once, with no question; a merge cannot be taken back. Off: nothing is merged by itself; you merge on GitHub.

Key `auto_merge.on`, default `false`.

## Teammates' PRs

### Automatic review

Your AI provider's session reviews new events by itself: a new PR, a push, a reply. Off: PRs are reviewed only when you
ask, so no session starts by itself and no usage, and Review now still runs one at the level set below. A rule that gives Full
review or Comments only still starts its PRs: the switch is the lowest rule for everyone
([Rules](../repos-and-rules/README.md#rules)). To stop every review, use Shut down or Manual. A pass already
running finishes (Stop on its card ends it). The switch is also in the Repos panel and the menu-bar panel.
Turned on, for all or for one repo, it starts a check at once, so the open PRs are queued now. In Manual the next
Check now does it.

Key `auto_review.on`, default `true`.

### Approve when clear

Only for PRs that get Full review: by default reviews leave comments only. Off (manual approve): you stay the
one who signs off. A review that finds nothing says "ready for approval", and the card gets the **Ready to approve** tag with
**Approve**, which approves only the head that was reviewed. On (auto approve): the review approves by
itself.

Key `auto_approve.on`, default `false`.

### Suggest conflict fixes

A PR in conflict with main gets one comment: per file, what each side changed and a suggested resolution, with a
snippet; the author decides. Only for other people's PRs: a conflict on your own gets a conflict session
([Solve conflicts by itself](#solve-conflicts-by-itself)). When main moves, pr-watch
tries each open PR's merge into main itself, in its own clone, at no usage; only a PR in conflict gets a short pass
(the review queue's, after the full reviews), once per conflict: main moving again with the same conflict starts
nothing. No lock, approval or change request. The comment is replaced when the conflicting files change, and deleted
when the conflict is gone. It counts toward the daily limit; the size limit counts only the PR's diff in the
conflicting files. A Not reviewed PR gets nothing.

The switch is under **Advanced**.

Key `suggest_conflicts.on`, default `true`; rules may set it per repo or author.

### Look into failing checks

A PR whose required check fails gets a short pass that reads the failed job's log, its attempts on the same commit
and main's last runs of the same workflow, and says per check what failed, why (the PR, a flaky test, or infra: the
runner, the network, a service) and a suggested fix, with a snippet when the fix is in the code; the author decides.
A check GitHub does not require gets no pass, and a pass never suggests splitting the PR. Others' PRs: a "Failing
checks" section in the PR's triage note, one fold per check, or one comment of its own while the PR has none; a check
that turns green leaves it, and it goes when none is left. Your own PRs: under the check on their My PRs card,
nothing on GitHub. Once per failing check and head, counted toward the daily limit; it waits after the full reviews
of its queue. A Not reviewed PR gets nothing.

The switch is under **Advanced**.

Key `investigate_checks.on`, default `true`; rules may set it per repo or author. On your own PRs it also decides the
rerun and the check session: PR Watch runs a red required check again once per head; still red, it starts a session
with that check as its one job (`pr-check`), and pushes what it stages. Off: the check waits for you.
