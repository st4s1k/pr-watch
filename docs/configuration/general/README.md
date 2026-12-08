# Settings → General

The name of PR Watch, and how long merged PRs and logs stay. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **General**.

![Settings, General](settings-general.png)

### Title

The name on the dashboard, in the notifications and on the Desktop app. Change it when you run two copies, or
just to make it yours.

Key `title`, default `PR watch`.

### Theme

The look is in Settings › **Appearance**: **Mode**, **Dark theme** and **Light theme**. The menu-bar icon follows the
menu bar, never the theme.

Kept by pr-watch, so the window and the menu-bar panel show the same theme, also after a restart. Not in
`config.json`: in `pr-watch.db` ([Themes](../../using/themes/README.md)).

### Merged PRs stay for

Under the **Advanced** fold of the section.

How long a PR that merged stays on the page: others' in the Merged list in PR reviews, yours in the
same list at the end of My PRs ([a merged PR](../../using/cards/README.md#a-merged-pr)). × takes one off the
page, a list's Clear all every one of that list; Delete branch deletes its branch on GitHub, after it asks. Off: a
PR leaves the page the moment it merges, and the check reads no merged PRs.

Key `merged_keep`, default `86400` (1 day), in seconds; `0` is Off. Pick a preset from the dropdown. Rule: at least
1 min, or Off.

### Keep logs for (days)

Each log holds only today. The days before sit in `archive/<name>-YYYY-MM-DD.log.gz` in the state folder, one file per
log per day (read one with `zless`); older ones go after this many days. The Logs sheet, Activity and the Sessions
sheet list the past days as long.

Key `keep_logs_days`, default `7`. Rule: a whole number of days from 1 to 90.
