# Logs

The full record, line by line: what the watcher saw on GitHub, what pr-watch did under your name, and every error. Read
it for the exact history of a PR. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![Logs at Events: a row per event, by day](logs.png)

**Logs** is a button at the bottom of the left bar. It, or **View › Show Logs**, opens the Logs pane, where the **Log**
dropdown picks **Events** or **Errors**. **Logs** in the menu-bar panel opens it too. The foot names the file the open log
reads and counts its lines. Every log shows the newest on top. **Activity** is a separate panel; see [Activity](../activity/README.md).

- **Events**: what the watcher saw on GitHub: new PRs, pushes, replies, resolved comments. A row per event, with the
  icon of its kind, plain in its colour, as in Recent: the event (`web #81: new PR by lena · Move the footer`), under it the time,
  how long ago, the PR's size and what the watcher decided (`18:18 · 9 h ago · 120 lines · review: auto`). A row with
  a PR opens it on GitHub. The foot says how many lines the file has.
- **Errors**: every error as it happened, newest first: the icon by severity, the message, under it the time, the
  severity, the part that failed and the repo; **Details** unfolds what it said. The **Errors** panel keeps one row
  per error with its count and Acknowledge: the **Errors** button on the left bar opens it.

Events and Errors:

- Grouped by day under **Today**, **Yesterday** or the day in full: the days newest first, in a day the newest row
  first.
- **Repo** and a text filter (Events: a PR number, a person, a word); **Severity** and **Source** (Errors). Each log
  keeps its filters while you view the other.
- New lines appear on top as they are written. While you have scrolled down, the view holds still and a **3 new**
  line at the top takes you up. **Show older**, at the list's bottom, loads the lines before the last 1000, back through the days kept ([Keep logs for](../../configuration/general/README.md#keep-logs-for-days)).
- **Show the file**: opens the file in your system file manager (`events.log` in the state folder; the Errors log's file is
  `pr-watch.db`), to copy it or open it in another app.

The Support bundle is one zip of `config.json`, `logs/*.log`, `errors.json` and `about.txt`. It holds the logs, the errors and the settings, with tokens and known names masked. Read it before you share it: names it cannot know may be left.

`spans.log` in the same folder notes how long each GitHub and Jira call, check round, session start and end, queue step and slow window frame took, one line each. It is kept like every log, for [Keep logs for](../../configuration/general/README.md#keep-logs-for-days) days, and nothing in it leaves the Mac. A span that runs over its limit shows as one warning in Errors. A window frame that was slow only because the computer was busy shows none. A check round line also notes the CPU the round used, the CPU used while resting before it, the app's memory and the app version, and a slow window frame notes the version. A frame over its limit also notes the window's own work, the computer's load and whether the computer was busy.

From the app's `bin/` folder or a checkout, run `bin/ticket-workflow events --follow` or `bin/ticket-workflow logs open events|actions`.

## In the new window

**Logs**, a button at the bottom of the left bar, opens the **Logs** panel. It follows one log at a time, picked in **Log**: Events (what the watcher saw on GitHub) or Errors (every error as it happened). One app process reads Logs in-process as it comes on screen, and the lines written since every 3 seconds while it shows.

- Lines stand newest first, under **Today**, **Yesterday** or the day in full. An event reads *"api #215: new PR by Lena Kim"*, then its time, how long ago and its details, and a click opens its PR. An error reads its message, then its time, how long ago, severity, source and repo, with a **Details** fold.
- **Repo** and a filter field (a PR number, a person, a word) filter Events. **Severity** and **Source** filter Errors. Each log keeps its own rows, so a switch back finds them where they were.
- New lines come on top. While you have scrolled down, the view holds still, and **3 new** over the list takes you up. **Show older** loads the lines before the last 1000.
- The foot names the file and counts its lines. **Show the file** opens it in your system file manager.
- The **Errors** panel opens from the icon bar only. Activity has a panel of its own, see [Activity](../activity/README.md).
