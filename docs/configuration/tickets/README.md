# Settings → Tickets

The Jira moves, testing statuses and how many sessions work at once. The ticket switches are in Automation.
Also here: **Open groups up to**, **Remind after**, the skill of **Start in my session** and the tickets folder.
Back to [Configuration](../README.md) or the [README](../../../README.md).
They are **Plan**, **Build**, Fully automatic, Ask for reviewers and Finish in Jira ([Automation](../automation/README.md)).
**Plan** and **Build** are also in the flow at the top of the **My tickets** tab
([The dashboard → My tickets](../../using/README.md)).

While **Build** (`tickets.auto_build`) is on, each PR of a story PR Watch builds gets a fix session of its own, named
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
note in the story's one status comment. The moves in Jira are PR Watch's own: see **Jira moves** below.

A question only someone else can settle, such as the architect, goes to **Questions for others** at the top of My
tickets ([The dashboard → My tickets](../../using/README.md)), asked in parts and copied from there. Their answer goes
back with the link to where it was decided, and the session puts the decision, with that link, in its plan, the PR's
description and the story's status comment. The story keeps each decision, and its PRs' private reviews read them.

Open it with ⚙, or the link `#settings/tickets`.

![Settings, Tickets](settings-tickets.png)

### Your instructions

This field sits in ⚙ Settings → Claude Code, in the **Advanced** fold, not on this tab.

Your own rules on top of PR Watch's own skill, `pr-implement`, which always runs when PR Watch's session plans and
builds one of your tickets. A plain list: where it applies (**Every repo**, or one repo), its kind, what it is,
**Edit** and **×**. Each change counts at once, so there is no **Save**. **×** asks first. It cannot be undone, and a
text instruction's file is deleted.

- **Add a file**: a path on your Mac, from `/` or `~/`, such as `~/Notes/coding-rules.md`. It is read again at each
  start, so an edit counts from the next one.
- **Add a skill**: one installed in `~/.claude/skills`, such as `ticket-workflow`. The session uses it only as
  checks, such as code and test style, scope and one commit. Its own steps, folders and other sessions do not apply.
  Where it says otherwise, `pr-implement`'s step holds: the plan and its stop, the questions to you, the branch, the
  push, the PR and Jira. So a skill that says "never push" still gets you a PR.
- **Add text**: rules you write here. Each text is kept as a file of its own in `<state folder>/instructions/`, never
  in `config.json`. A text says who reads it: every session that reads your instructions, or only the story's session
  (the private reviews and fix sessions then leave it out).

The order: every repo's come first, then the repo's own, each in the list's order. Where two differ, the later one
wins, so a repo's own rules win. All three win over `pr-implement` where they differ: the branch's name, the
commits, the PR's title and description, the scope, the order of the work and what to check. A skill you add is in
the session's context from its first message, with the code and test skills it points to; no session has to
remember to call it. One exception: where a skill says to ask or wait for your word and a switch of PR Watch's is
on for that step (Build by itself, Merge, a Jira move set to by itself), the switch wins. With the switch off, the
session asks on the ticket's row. At each start PR Watch writes your instructions to `instructions.md` in the
ticket's folder, and the session reads that file first.

A repo you no longer watch shows grey: its instructions apply to no start until you watch it again. A file or
skill that is gone shows red on the list. It also stops the start: the ticket's row says *"Could not start:
your rules file is gone: ~/Notes/coding-rules.md"*, with **Start** to try again.

Only PR Watch's limits stand above them. Whatever they say, a guard refuses a merge, a push to main or to another
branch, a write in your own checkout and a write to Jira; a step it refuses is left out.

On the phone the list only shows: change it on the Mac itself. Kept in `<state folder>/instructions/list.json`.
Each change is a line in `settings.log`, shown in Activity.

### Jira moves

Four points of a ticket's work, each with the Jira status PR Watch moves the ticket to and **How**. The rows: **Start**
(the subtask, and its story while it is in To Do), **PR opened**, **Merged**, and **Story done** (the last subtask
merged, also the PR of a ticket with no story). The statuses are your project's own, read from Jira once a
day; **Read again** under the rows reads them now. When that read fails, the page says so in red and the lists
keep the last read. The time is your Mac's. **— (no move)** moves nothing. **How** is **By itself** (PR Watch
moves it at the next check) or **Ask me** (the ticket's row on **My tickets** asks first: **Move** or **Not now**).
The defaults, for a new install only: In Progress, Pending and Closed by itself, Ready to Test asked. A team with no
Pending picks its own.

PR Watch's own code makes every move, along the shortest path of Jira transitions that passes no done, Won't Do,
Blocked, Closed or Reopened status but its target; the session moves nothing. A status no such path reaches moves
nothing, and the row's owner line says so in amber, such as "You: Jira has no way from Pending to Ready to Test."; its
hover lists what Jira offers. A start moves only a ticket in To Do, and nothing leaves Jira's done statuses. When Jira does not
answer, the row and the Errors panel say so and the next check tries again.

A ticket already at or past the target, by the order of its board's columns, or done, is not asked and not moved; a
question it had goes away. A status the board does not list asks as before. Before each move, and at each check of an
open question, the QA note is read again: when QA cannot test it, the target is Closed.

PR Watch also logs the time worked on each subtask, by itself: a session's work, minus every stretch of over 15
minutes with no turn, goes on its subtask when the session ends and before the move to Pending, which Jira refuses
for a subtask with no time. A fix session splits its time over the tickets of the PRs it pushed. A story gets none.
`prw jira worklog <KEY> <time>` logs time by hand, for a correction.

Key `tickets.jira_moves`, each point `{"status", "how"}` (`start`, `pr`, `merge`, `story`; how `auto` or `ask`).

### Open groups up to

`tickets.open_up_to`, default `"Pending"`. In each active sprint on My tickets, the tickets sit in a fold per Jira
status, in the board's column order. The folds up to this status start open, the rest folded. A fold you press stays so
until the page reloads. Shown once Jira is connected.

### Testing statuses

A ticket of yours in testing stays yours on **My tickets**, whoever tests it. A tester may take it in Jira; it is
never shown as reassigned. A status with "test" or "QA" in its name counts by itself, such as *In Testing* or
*Ready for QA*. Name your team's other testing statuses here, split by commas, such as `Verify, UAT`. Case does not
matter. PR Watch reads Jira's status names once a day.

Key `tickets.testing_statuses`, default `""`.

### Sessions at once

How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. A session counts from its
start until its PR. The tickets **Plan** starts next wait their turn: their line says *"Queued · 1st"*. Each
session uses your Claude plan.

Key `tickets.at_once`, default `1`. Rule: a whole number from 1 to 4.

### Remind after

A state that waits for you reminds you once, after this many hours, on its card in the state map and in a
notification. They are **Plan ready**, **Stopped**, **Asks you**, **Not yours**, **Waits for GitHub**, **Your call**,
**Held** and **Merge refused**. A state you leave sooner never reminds. The notification follows your Notifications
switch and working hours; one held back by them comes at the next check inside the hours.

Key `tickets.remind_hours`, default `4`. Rule: a whole number from 1 to 168.

### Start in my session

A skill of yours, such as `ticket-workflow`, picked from the ones installed in `~/.claude/skills`. With one picked,
each row of **My tickets** gets a **⋯** menu at its right end, with **Start in my session**. It opens your own Claude
session on that ticket. Its first prompt is *"Use the ticket-workflow skill: let's work on ABC-123"*, and you drive it.

The session is yours, not PR Watch's: your settings and your permission rules, and no guard. It opens in your local
folder of the repo PR Watch picks for the ticket. Set that folder by clicking the repo's row (its chevron) in Repos & rules. Its terminal
opens on the page, and **Open terminal** in the same menu opens it again while it runs.

PR Watch claims the ticket first, so its own session never starts there. The row then says *"You claimed it"*, and
*"Your session is on it"* once Claude Code lists your session. The claim stays after your session ends: a ticket you
began stays yours. The menu item does not show while a session is on the ticket already, yours or PR Watch's. It
shows only on the Mac.

**None** turns it off. A pick counts at once: no **Save** needed. On the phone it only shows. Kept in
`<state folder>/instructions/mine.json`, and each change is a line in `settings.log`.

### Tickets folder

Where Claude keeps the tickets it read, its notes on each one and its review records. Change it to keep them with
your other work.

Key `tickets_dir`, default `~/tickets`.
