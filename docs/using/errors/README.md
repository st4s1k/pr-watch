# Errors

Every problem pr-watch ran into, once each, with what to do, and a health check of every part. Open it when the
chip is not green. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Errors: a critical error with its fix, a warning, and the health check below](errors.png)

**Errors**, a button at the bottom of the left bar, opens the **Errors** panel. It shows a count while some are open, red when one is an error or critical.

## The list

- Newest first: how bad (**Critical**, **Error**, **Warning**, **Info**), where from, how often and when, the fix,
  and a link. **Details** opens what it said.
- Filter by **Severity** and **Source**.
- **Copy details** puts the whole record on the clipboard.
- **Acknowledge** (one, **Acknowledge all**, or the ones a filter shows) takes it off the count.
- An acknowledged error comes back when it happens again after it stopped: a check step, a reference repo, an update
  check or a background review that worked in between; any other error after an hour without it.
- **Logs folder** opens the folder in Finder; **Support bundle** makes one zip. It holds the logs, the errors and the settings, with tokens and known names masked. Read it before you share it: names it cannot know may be left. **Report a bug** opens GitHub's bug report form with only the app version and OS filled in.
- In a terminal: `ticket-workflow errors` lists the open ones, newest first (`--all`: every one; `--json`: one
  list for a script, its fields only added to, never renamed).
- `ticket-workflow errors-ack <id> ...` (or `--all`) acknowledges them, as **Acknowledge** does, and prints how
  many.
- `ticket-workflow report "<what went wrong>"` adds one: a Warning, with no notification. **Details** says
  *Reported by session <id>*, else *you*; `--pr web 77` names and links that PR, `--detail <text>`
  adds what it printed. It prints the record's id. The review sessions and the pr-review and jira-ticket skills
  report a PR Watch problem this way, with no question to anyone. A private review's report also reaches its story's
  session as one message, and no session above it.

What goes there: a check that failed, GitHub down, your token signed in as someone else; an update, an update check or a
reference-repo fetch that failed; a Settings save or a watcher that would not load; a background review that did not
start, was stopped at its time limit, or whose session died; the steps that sessions were refused, one record a week
with up to three examples for each reason; Claude Code not installed; a problem a session or you reported. All kept in `pr-watch.db`, once per distinct error; the same error again only counts up. GitHub, Jira, Anthropic and Google tokens, logins in URLs and passwords are blanked out in Errors and logs.

No network is a pause, not errors. The first failure that can't reach GitHub (or Claude) pauses PR Watch and is one
info record, **Can't reach github.com from this Mac**, never a notification. While paused, no other failure that
means the network is written. The record closes once the health check is green, with any others the drop left. It is
written once the pause is a minute old, dated from the drop's start: a drop under a minute leaves no record. When you
watch more than one GitHub server, PR Watch pauses only when every server is away; one unreachable server stops only
its own repos.

## Notifications

An Error or a Critical one is also a macOS notification:

- The first time; then **Still failing since 14:02** every 30 minutes until you acknowledge it (⚙ Settings →
  **Still failing after (min)**; `0`: only the first time).
- Once it has worked again for 10 minutes: **web watch works again**, or **Fixed: …**.
- A warning or an info shows only here.
- A critical error always notifies, also with **Notifications** off and in Manual. **Shut down** stops them all.
- Critical: GitHub refuses your sign-in, GitHub is signed in as someone else, `config.json` does not read, or a review's lock stays on.
- Errors with one cause at once (a refused token fails every repo) are one notification.

## Health

Sits after open errors and starts folded when every check is green. It opens on its own when any check is not green. One line per part, green, amber or red, with the fix under a problem. **Check again** runs it now. While the panel is open, Health also looks again after each check ends. Pressed, it reads **Checking…** while it runs and the lines dim; then a line next to the heading says what came of it: **Checked 15:12 · nothing changed**, or **1 changed: Updates** in amber, its line lit for a few seconds (a part changed when its colour did, or it came or went), or **Check failed** in red, the lines kept.

- **Each repo**: it reads, or it is red; amber **not reached** when the network or VPN is out.
- **GitHub login on each host**: signed in as you, or red; amber **not reached** while the network is out.
- **Background reviews**, while on: whether one can start, and which one runs. Turns amber from a week before Claude Code's sign-in ends, with a button to sign in again. Also amber when a program gave no answer to its sign-in check: **no answer since** the time, and why. PR Watch keeps what it knew and looks again at the next check; **Check again** looks now. Never red, with no sign-in button.
- **State folder**: can it be written, also on a full disk.
- **Config**: `config.json` checked as ⚙ Settings checks it.
- **Updates**: the last look for a new release; goes amber when an update check fails.
- **State checks.** When red, Health also lists Antigravity telemetry, Database, Errors, Last check, Sessions, Waiting sessions, Late moves, Missed moves, State against the world, and Refused rebases. Each names a problem PR Watch found in its own state, with the fix under it.

The menu-bar panel's **Errors** row opens the window's **Errors**: see [The menu-bar panel](../menu-bar-panel/README.md).

## In the new window

**Errors**, a button at the bottom of the left bar, opens the **Errors** panel. One app process reads Errors and Health in-process as the panel opens, and again every 10 seconds.

- The button's badge shows how many errors are open. Its colour is that of the worst one. It is red for an error or critical, and amber for a warning.
- **Health** sits after the errors list and starts folded while every check is green. It opens on its own when any check is not green, and looks again after each check ends while the panel is open. **Check again** runs it now and checks GitHub via your API token. A line says what came of it, such as *"Checked 14:41 · 1 changed: Updates"*, and the part that changed since the last check stays lit for four seconds. PR Watch says which parts changed. A failed check says why and keeps the lines. GitHub logins and repos turn amber with **not reached** when the network drops.
- **Severity** and **Source** filter the list. **Acknowledge all** reads **Acknowledge shown** under a filter, and never takes the rows the filter hides.
- Each open error shows how bad it is, where it is from, how often and when, its fix and its link. **Copy details**, **Acknowledge** and **Details** are on its row.
- Acknowledged errors, and errors that work again, fold under **Resolved (N)**.
- **Logs folder**, **Support bundle** and **Report a bug** sit under the title.
- One press runs at a time. While **Acknowledge**, **Logs folder** or **Support bundle** waits for PR Watch, those buttons are off.
