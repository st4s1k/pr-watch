# Settings › Tickets

Ticket automation checkboxes, Jira moves, testing statuses, and how many sessions work at once (PR Watch Plus only).
Also here: **Open groups up to**, **Remind after**, the skill of **Start in my session**, and the tickets folder.
**Your instructions** are in [Settings › AI provider](../ai-provider/README.md#your-instructions).
Back to [Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **Tickets**. A ticket's card on **My tickets** also has its own **Fully automatic** switch ([Using PR Watch › My tickets](../../using/README.md)).

![Settings, Tickets](settings-tickets.png)

### Ticket checkboxes

| Checkbox | Where | Key and default | What it does |
| --- | --- | --- | --- |
| **Plan by itself** | Top of Tickets | `tickets.auto_plan` (`false`) | Plans To Do and unclaimed In Progress tickets in active sprints during working hours, skipping Jira Blocked and Flagged tickets. Off waits for **Start**. |
| **Build by itself** | Top of Tickets | `tickets.auto_build` (`false`) | Builds ready plans during working hours without waiting for **Build it**. |
| **Fully automatic** | Top of Tickets | `tickets.auto_full` (`false`) | Turns on **Auto-fix**, **Auto-push**, and automatic Jira moves for tickets PR Watch starts. |
| **Finish in Jira** | **Advanced** fold | `tickets.finish_in_jira` (`true`) | Posts and updates the story's Jira status comment and QA notes after PRs open and merge. With a teammate's subtask in the story, also decides whether your merged subtask takes the story's move, waits or stays. |

<details>
<summary>How ticket sessions, PR status lines, Jira status comments, and questions work</summary>

While **Build by itself** (`tickets.auto_build`) is on, each PR of a story PR Watch builds gets a fix session of its own, named
by its ticket, repo, PR and job, like `ABC-121-api-199-fix` (a second one for the same PR adds `-2`). The PR's findings, teammates' comments and failing checks go there, never to the story's
implementing session, which only builds and hears one line on each push. The PR's merge ends its fix session.

The status line at the bottom of a story's session window shows its PRs' state, one line each, such as
`#107 check red`, `#108 2 findings`, `#110 waits on #109` or `#113 merged`. PR Watch's code writes it at each check
into `prs-status.txt` in the ticket's folder; it costs no Claude turn.
The same lines, headed "Your story's PRs now:", go under every message PR Watch sends the session and are added
to every prompt you type there, so it never answers from an old picture.

PR Watch's code also wakes the session with one message, once each, and only when a PR of the story merged or was
closed, a criterion is missed or partly met, or a PR is stuck with nobody on it. It never wakes it for findings, checks
that are not required or rebases that went fine.

After its PR merges, the session finishes the delivery (**Finish in Jira**): the PR's description made true, the QA
note in the story's one status comment. The moves in Jira are PR Watch's own: see **Jira moves** below. PR Watch itself
posts your story's status comment at its first ready pull request, or when a ticket with no code ends. It
keeps the facts in the comment true at each check: a row per pull request with its state, and what the
story waits on. The words come from the command that changes them: `step <KEY> done`, `settled … fixed` and
`jira transition` take `--words <file>` or `--words none`. With no comment to put them in yet, or while Jira is down, PR
Watch keeps the words and puts them in at a later check. Words Jira refuses are not sent again until the session gives
other words, the ticket changes or PR Watch is updated. When your story ended and **For QA** still says nothing, its card
names who writes it: its session, which PR Watch resumes once, then you. A resume that could not start is tried up to three
times before it is yours. After two hours with no note it is one error in the Errors panel; both go once the note is
there. It changes only its own lines. It does not touch a closed ticket or a teammate's story. A wait you
delete there comes back while it is still true. Off with Finish in Jira.

A question only someone else can settle, such as the architect, goes to **Questions** at the top of My
tickets ([The dashboard › My tickets](../../using/README.md)). Each row has a chat button to discuss it, and notes have **Dismiss**. Their answer goes
back with the link to where it was decided, and the session puts the decision, with that link, in its plan, the PR's
description and the story's status comment. The story keeps each decision, and its PRs' private reviews read them.

</details>

### Jira moves

Five points of a ticket's work, each with the Jira status PR Watch moves the ticket to and **How**. The rows: **Start**
(the subtask, and its story while it is in To Do), **PR opened**, **Merged**, and **Story done** (the last subtask
merged, also the PR of a ticket with no story), and **A part by hand is left**, which also has **a subtask** pick:
**Close it, checks to its story** or **Move it as this row**. The statuses are your project's own, read from Jira once a
day; **Read again** under the rows reads them now. When that read fails, the page says so in red and the lists
keep the last read. The time is your Mac's. **— (no move)** moves nothing. **How** is **By itself** (PR Watch
moves it at the next check) or **Ask me** (the ticket's row on **My tickets** asks first: **Move** or **Not now**).
With **Fully automatic** on, every move is made by itself, even on an **Ask me** row.
The defaults, for a new install only: In Progress, Pending and Closed by itself, Ready to Test asked. A team with no
Pending picks its own.

PR Watch's own code makes every move, along the shortest path of Jira transitions that passes no done, Won't Do,
Blocked, Closed or Reopened status but its target; the session moves nothing. A status no such path reaches moves
nothing, and the row's owner line says so in amber, such as "You: Jira has no way from Pending to Ready to Test."; its
hover lists what Jira offers. A start moves only a ticket in To Do, and nothing leaves Jira's done statuses. When Jira does not
answer, the row and the Errors panel say so and the next check tries again. A ticket Jira reopens after its merge goes
back to Plan, and its fix PR's merge moves it again.

A ticket already at or past the target, by the order of its board's columns, or done, is not asked and not moved; a
question it had goes away. A status the board does not list asks as before. Before each move, and at each check of an
open question, the QA note is read again: when QA cannot test it, the target is Closed. When all your subtasks of your
story are finished, a teammate's subtask is still open and For QA says something can be tested, your last finished
subtask goes to the **Story done** status instead of Closed, and closes once the story moves unless QA has taken it.
After its last merge a ticket stands at **Moving in Jira**, between Finishing and Done, until Jira is at each status
its rows name; the start and PR rows run while it works, at the step that wants them. At each check PR Watch reads Jira
and moves the ticket only when Jira is behind: never back, never out of done, and a move you made by hand ahead of the
target is left alone. Then the ticket is Done. A story's move (or a ticket's with no story) at its last merge waits
first: while a merged ticket of it is still finishing, or main's run of the last merge commit goes or is red. The
ticket's row says "Moving in Jira · waits for main's run of abc1234 · its test job queued since 14:47" or "Main's run
build is red on abc1234.", linked to the job. It moves, or asks, once that run or a later run of main is green. A repo with no checks on main never waits. **Not now** on a
move at Moving in Jira ends the step as Done without the move, when it is the only move the step owes; with two (a
subtask's merge, then its story), the other is made or asked at the next check. A move Jira cannot make (no
offered way from its status) goes to **Your call**. The row names the status and the moves Jira offers. It leaves
when Jira reaches the target, offers a way again, or you press Not now. A ticket merged with no step of PR
Watch's (a PR you opened by hand) is moved as before, from its merged PR.

PR Watch also logs the time worked on each subtask, by itself: a session's work, minus every stretch of over 15
minutes with no turn, goes on its subtask at the first check that reaches Jira after the session ends, and before the
move to Pending, which Jira refuses for a subtask with no time. Time Jira could not take is tried again at each check,
for 30 days at most. A fix session splits its time over the tickets of the PRs it pushed. A story gets none.
To correct logged time by hand, edit the worklog in Jira, or run `bin/ticket-workflow jira worklog <KEY> <time>` from the app's `bin/` folder or a checkout.

Key `tickets.jira_moves`, each point `{"status", "how"}` (`start`, `pr`, `merge`, `story`, `hand`; how `auto` or `ask`). A ticket whose plan has a You step not ticked takes the
`hand` row (default Pending) at its merge in place of `merge` or `story`, then shows as your own task. Once the
ticket is at that status, `logs/actions.log` says `<KEY>: left in Pending, a part by hand is left: <what>`. A session that
hands a ticket back with `yield` makes the same move. Once you press **Done** on
its steps, the ticket takes its `merge` row (a subtask) or its `story` row (a lone ticket) in place of `hand`.

A ticket whose plan says `By hand:` first goes to **Local work**, after Finishing. PR Watch starts a Local work session
in the ticket's folder. It does each part a session can do on this Mac. It writes what it did and saw in a Jira
comment and in a `## Local work <KEY> <date>` section of the ticket folder's `WORK.md`. It marks each part `pass`,
`fail` or `yours` in `local.json`, and PR Watch reads only that file. With every part passed, the ticket moves on by
its `merge` or `story` row, and you get no task. A failed part stays at Local work and shows on the card. A part
marked `yours` takes the `hand` row and shows as your own task. That is another person's step, a sign-in the session
lacks, a deploy, or a call the guard refuses. The model and effort of this session are the **Local work on a
ticket** row in Settings.

A ticket with nothing to code, whose plan has only `- You:` steps, goes from Planning straight to **Local work**. No PR
is needed, and PR Watch makes it no task of yours before that session looked. After that it moves in Jira by the same
rows as a merged ticket: `merge` for a subtask, `story` for a ticket with no parent, `hand` for a part marked `yours`.
When no session works on it any more, you can do the part by hand and close the ticket in Jira: the next check marks it Done.

### Open groups up to

`tickets.open_up_to`, default `"Pending"`. In each active sprint on My tickets, the tickets sit in a fold per Jira
status inside the sprint's fold, in the board's column order. The folds up to this status start open, the rest folded. A fold you press stays so
until the page reloads. Shown once Jira is connected.

### Testing statuses

A ticket of yours in testing stays yours on **My tickets**, whoever tests it. A tester may take it in Jira; it is
never shown as reassigned. A status with "test" or "QA" in its name counts by itself, such as *In Testing* or
*Ready for QA*. Name your team's other testing statuses here, split by commas, such as `Verify, UAT`. Case does not
matter. PR Watch reads Jira's status names once a day.

Key `tickets.testing_statuses`, default `""`.

### Sessions at once

How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. A session counts from its
start until its PR. The tickets **Plan by itself** starts next wait their turn: their line says *"Queued · 1st"*. Each
session uses your Claude Code or Antigravity plan.

Key `tickets.at_once`, default `1`. Rule: a whole number from 1 to 4.

### Remind after

A state that waits for you reminds you once, after this many hours, with `reminded HH:MM` on the ticket row and in a
notification. They are a ticket's **Plan ready**, **Your call**, **New comment**, **Stopped**, **Not yours**, **Over**, and unconfirmed own-task **Moving in Jira** or **Done**, a parked ticket, a question's **Asked**,
a PR's **Checks running**, **Waits for approval**, **Ready to merge**, **Staged**, **Your call**, **Stopped**, and **Merge refused**, a finding's **Your call**, and a session
that **Waits for approval**. A teammate's PR never reminds, nor does a PR you moved to **Not reviewed**. The notice names who it waits for: you, GitHub or your teammates. A state you leave sooner never reminds. The notification follows your Notifications
switch and working hours; one held back by them comes at the next check inside the hours.

Key `tickets.remind_hours`, default `4`. Rule: a whole number from 1 to 168.

### What each session loads

Each session PR Watch starts on a ticket or a PR loads one page for its step. The steps are plan and build, the
private review, fix, the review of others' PRs, conflict and check. The page holds PR Watch's start and end of the
step, then one main piece, then your appends. The main piece is PR Watch's own; the window only adds appends. Every repo's
appends come first, then the repo's own, and the later one wins where two differ. A review's page loads only its own
step's pieces, never the build's. A private review of a PR built on its ticket also reads your plan and build pieces
for its repo, as the ticket's rules; never those of another step. A piece that is gone stops that step's start. The ticket's row names it, with **Start** to try
again. The pages are kept in `<state folder>/instructions/pages/`.

### Start in my session

A skill of yours, such as `ticket-workflow`, picked from the ones installed in `~/.claude/skills`. With one picked,
**Start in my session** appears among the actions at the right end of each **My tickets** row and on its opened card. It opens your own Claude
session on that ticket. Its first prompt is *"let's work on ABC-123"*, and you drive it. It starts with a page of
its own. Its main piece is PR Watch's ticket steps, then come your appends of that step. The skill
you picked comes as its last piece. PR Watch's own sessions' limits and step words are not on it.

The session is yours, not PR Watch's: your settings and your permission rules, and no guard. It opens in your local
folder of the repo PR Watch picks for the ticket. Set that folder behind the repo's **Details** link in Repos & rules. Its terminal
opens on the page, and **Open terminal** on the row or card opens it again while it runs.

PR Watch claims the ticket first, so its own session never starts there. The row then says *"Claimed by <name>"* and
shows whether the session is working, idle or not running. The claim stays after your session ends: a ticket you
began stays yours. **Start in my session** does not show while a session is on the ticket already, yours or PR Watch's. It
shows on any OS whenever Claude Code is an active provider.

**None** turns it off. A pick counts at once: no **Save** needed. Kept in
`<state folder>/instructions/mine.json`, and each change is a line in `logs/settings.log`.

### Tickets folder

Where Claude keeps the tickets it read, its notes on each one and its review records. Change it to keep them with
your other work.

Key `tickets_dir`, default `~/tickets`.
