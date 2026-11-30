# Logs

The full record, line by line: what the watcher saw on GitHub, what pr-watch did under your name, and every error. Read
it for the exact history of a PR. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The Logs sheet at its Events tab: by day, a row per event](logs.png)

**Logs**, first of the links at the top of the side column, opens the Logs sheet at **Events**; **Activity**, further along, opens it at
**Activity**. So do **Logs** in the menu-bar panel and the app's **View → Logs** (⌘L). A sheet like Errors, over the
dashboard; the line under its title names the file the open tab reads. The address `#logs/events`, `#logs/activity`
or `#logs/errors` opens it at that tab. Every tab shows the newest on top, and its foot says so: **newest first**.

- **Events**: what the watcher saw on GitHub: new PRs, pushes, replies, resolved comments. A row per event, with the
  icon of its kind, plain in its colour, as in Recent: the event (`web #81: new PR by lena · Move the footer`), under it the time,
  how long ago, the PR's size and what the watcher decided (`18:18 · 9 h ago · 120 lines · review: auto`). A row with
  a PR opens it on GitHub. The tab says how many lines the file has.
- **Activity**: what pr-watch did under your name: review passes, updates, settings changes. See
  [Activity](../activity/README.md).
- **Errors**: every error as it happened, newest first: the icon by severity, the message, under it the time, the
  severity, the part that failed and the repo; **Details** unfolds what it said. The **Errors** sheet keeps one row
  per error with its count and Acknowledge: **Errors · 2 open**, at the right of the tabs, opens it.

Events and Errors:

- Grouped by day under **Today**, **Yesterday** or the day in full: the days newest first, in a day the newest row
  first.
- **Repo** and a text filter (Events: a PR number, a person, a word); **Severity** and **Source** (Errors). A tab's
  filters stay while another tab shows.
- New lines appear on top as they are written. While you have scrolled down, the view holds still and a **3 new**
  line at the top takes you up. **Show older**, at the list's bottom, loads the lines before the last 1000, back through the days kept ([Keep logs for](../../configuration/general/README.md#keep-logs-for-days)).
- **Show the file in Finder**: the file itself (`events.log` in the state folder; the Errors tab's file is
  `pr-watch.db`), to copy it or open it in another app. Only on the Mac itself.

The Support bundle holds `logs/*.log` and `errors.json`.

In a terminal: `prw events --follow`, `prw logs open events|actions`.

## In the new window

**Logs**, a button at the bottom of the left bar of `prw window`, opens the **Logs** panel. It follows one log at a time, picked in **Log**: Events (what the watcher saw on GitHub) or Errors (every error as it happened). It reads `prw serve` (`/api/logs`) as it comes on screen, and the lines written since every 3 seconds while it shows.

- Lines stand newest first, under **Today**, **Yesterday** or the day in full. An event reads *"api #215: new PR by Lena Kim"*, then its time, how long ago and its details, and a click opens its PR. An error reads its message, then its time, how long ago, severity, source and repo, with a **Details** fold.
- **Repo** and a filter field (a PR number, a person, a word) filter Events. **Severity** and **Source** filter Errors. Each log keeps its own rows, so a switch back finds them where they were.
- New lines come on top. While you have scrolled down, the view holds still, and **3 new** over the list takes you up. **Show older** loads the lines before the last 1000.
- The foot names the file and counts its lines. **Show the file** shows it in Finder, on the Mac itself.
- **Errors · 2 open** opens the **Errors** panel. Activity has a panel of its own, see [Activity](../activity/README.md).
