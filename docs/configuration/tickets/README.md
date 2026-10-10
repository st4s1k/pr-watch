# Settings → Tickets

What happens to your Jira tickets by itself, and your own rules for PR Watch's session on them. Back to [Configuration](../README.md) or the [README](../../../README.md).
The switches themselves sit in the flow at the top of the **My tickets** tab: **Plan**, **Build** and **Ready**
([The dashboard → My tickets](../../using/README.md)).

Open it with ⚙, or the link `#settings/tickets`.

![Settings, Tickets](settings-tickets.png)

### Your instructions

Your own rules on top of PR Watch's own skill, `pr-implement`, which always runs when PR Watch's session plans and
builds one of your tickets. A plain list: where it applies (**Every repo**, or one repo), its kind, what it is,
**Edit** and **×**. Each change counts at once: no **Save** needed.

- **Add a file**: a path on your Mac, from `/` or `~/`, such as `~/Notes/coding-rules.md`. It is read again at each
  start, so an edit counts from the next one.
- **Add a skill**: one installed in `~/.claude/skills`, such as `ticket-workflow`. The session uses it as rules, for
  what to look for and check. Its own steps, folders and other sessions do not apply.
- **Add text**: rules you write here. Each text is kept as a file of its own in `<state folder>/instructions/`, never
  in `config.json`.

The order: every repo's come first, then the repo's own, each in the list's order. Where two differ, the later one
wins, so a repo's own rules win. At each start PR Watch writes them to `instructions.md` in the ticket's folder, and
the session reads that file first.

A repo you no longer watch shows grey: its instructions apply to no start until you watch it again. A file or
skill that is gone shows red on the list. It also stops the start: the ticket's row says *"Could not start:
your rules file is gone: ~/Notes/coding-rules.md"*, with **Start** to try again.

None of them lifts PR Watch's limits. Whatever they say, a guard refuses a merge, a push to main or to another branch,
and work in your own checkout.

On the phone the list only shows: change it on the Mac itself. Kept in `<state folder>/instructions/list.json`.
Each change is a line in `settings.log`, shown in Activity.

### Build by itself up to (points)

**Build**, the second switch of My tickets' flow, builds a ready plan without your **Build it**, but only for a
ticket of up to this many story points. A ticket with no points never builds by itself: it waits for you. The switch
itself is `tickets.auto_build`, off by default.

Key `tickets.build_max_points`, default `3`. Rule: a whole number of 0 or more.

### Sessions at once

How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. A session counts from its
start until its draft PR. The tickets **Plan** starts next wait their turn: their line says *"Queued · 1st"*. Each
session uses your Claude plan.

Key `tickets.at_once`, default `1`. Rule: a whole number from 1 to 4.
