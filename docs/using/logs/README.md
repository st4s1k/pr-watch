# Logs

The full record, line by line: what the watcher saw on GitHub, and what pr-watch did. Read it when you need the
exact history of a PR. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The Logs window at the actions log: by day, each line with its repo and PR](logs.png)

**Events log** or **Actions log**, in the tabs row (or **Logs** in the menu-bar panel), open the Logs window at that
log. In the app it is a window of its own (one, its size remembered); in a browser a popup window.

- **Events**: what the watcher saw on GitHub: new PRs, pushes, replies, reviews.
- **Actions**: what pr-watch did under your name: comments, change requests, dismissals, approvals, each with its link.
- Grouped by day, newest at the bottom. A PR's number opens it on GitHub.
- **Filter**: a repo, a PR number, a word.
- **Follow new lines**: new lines appear as they are written and the view stays at the bottom. Scrolling up pauses
  it. **Show older** loads the lines before.
- **Show the file in Finder**: the file itself (`events.log`, `actions.log` in the state folder), to copy it or open
  it in another app.

In a terminal: `pr-watch-ctl.sh events` / `log`.
