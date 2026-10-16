# Settings → Tickets

What happens to your Jira tickets by itself, your own rules for PR Watch's session on them, and the skill your own
session starts with. Back to [Configuration](../README.md) or the [README](../../../README.md).
The switches themselves sit in the flow at the top of the **My tickets** tab: **Plan**, **Build** and **Ready**
([The dashboard → My tickets](../../using/README.md)).

While **Build** (`tickets.auto_build`) is on, each PR of a story PR Watch builds gets a fix session of its own, named
like `ABC-121 · Fixing #199`. The PR's findings, teammates' comments and failing checks go there, never to the story's
implementing session, which only builds and hears one line on each push. The PR's merge ends its fix session.

Open it with ⚙, or the link `#settings/tickets`.

![Settings, Tickets](settings-tickets.png)

### Your instructions

Your own rules on top of PR Watch's own skill, `pr-implement`, which always runs when PR Watch's session plans and
builds one of your tickets. A plain list: where it applies (**Every repo**, or one repo), its kind, what it is,
**Edit** and **×**. Each change counts at once: no **Save** needed.

- **Add a file**: a path on your Mac, from `/` or `~/`, such as `~/Notes/coding-rules.md`. It is read again at each
  start, so an edit counts from the next one.
- **Add a skill**: one installed in `~/.claude/skills`, such as `ticket-workflow`. The session uses it only as
  checks, such as code and test style, scope and one commit. Its own steps, folders and other sessions do not apply.
  Where it says otherwise, `pr-implement`'s step holds: the plan and its stop, the questions to you, the branch, the
  push, the draft PR and Jira. So a skill that says "never push" still gets you a draft PR.
- **Add text**: rules you write here. Each text is kept as a file of its own in `<state folder>/instructions/`, never
  in `config.json`.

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

### In Progress when it starts

Once PR Watch's session on a ticket starts, by your **Start** or by **Plan**, the next check moves the ticket from To
Do to In Progress in Jira. Your team then sees it taken. It moves only a ticket in To Do, once per start: **Build
it**, **Stop** and **Resume** move nothing. A subtask that waits moves when its own session starts. When Jira does
not answer, the Errors panel says so and the next check tries again. Off: PR Watch never moves a ticket.

Key `tickets.in_progress_at_start`, default `true`.

### Ask for reviewers

At the check after **Ready** marks a PR ready for review, GitHub has asked its code owners. When it asked nobody and
nobody reviewed the PR yet, PR Watch asks one person who reviewed the repo's PRs merged in the last 30 days. They take
turns by login, so the next PR asks the next one. Never a bot, never you. One line in Activity says whom it asked. When
GitHub refuses, the Errors panel says so and the next check asks again. Off: nobody is asked.

Key `tickets.ask_reviewers`, default `true`.

### Testing statuses

A ticket of yours in testing stays yours on **My tickets**, whoever tests it. A tester may take it in Jira; it is
never shown as reassigned. A status with "test" or "QA" in its name counts by itself, such as *In Testing* or
*Ready for QA*. Name your team's other testing statuses here, split by commas, such as `Verify, UAT`. Case does not
matter. PR Watch reads Jira's status names once a day.

Key `tickets.testing_statuses`, default `""`.

### Sessions at once

How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. A session counts from its
start until its draft PR. The tickets **Plan** starts next wait their turn: their line says *"Queued · 1st"*. Each
session uses your Claude plan.

Key `tickets.at_once`, default `1`. Rule: a whole number from 1 to 4.

### Start in my session

A skill of yours, such as `ticket-workflow`, picked from the ones installed in `~/.claude/skills`. With one picked,
each row of **My tickets** gets a **⋯** menu at its right end, with **Start in my session**. It opens your own Claude
session on that ticket. Its first prompt is *"Use the ticket-workflow skill: let's work on ABC-123"*, and you drive it.

The session is yours, not PR Watch's: your settings and your permission rules, and no guard. It opens in your local
folder of the repo PR Watch picks for the ticket. Set that folder with the repo's **⋯** in Repos & rules. Its terminal
opens on the page, and **Open terminal** in the same menu opens it again while it runs.

PR Watch claims the ticket first, so its own session never starts there. The row then says *"You claimed it"*, and
*"Your session is on it"* once Claude Code lists your session. The claim stays after your session ends: a ticket you
began stays yours. The menu item does not show while a session is on the ticket already, yours or PR Watch's. It
shows only on the Mac.

**None** turns it off. A pick counts at once: no **Save** needed. On the phone it only shows. Kept in
`<state folder>/instructions/mine.json`, and each change is a line in `settings.log`.
