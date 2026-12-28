# Settings › General

Appearance, checking, updates, and how long merged PRs and logs stay. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **General**. Checking interval, notifications, and working hours are documented in [Checking](../checking/README.md), update fields in [Updates](../updates/README.md), and clone-only update settings in [Advanced](../advanced/README.md).

![Settings, General](settings-general.png)

### Appearance

At the top of **General**: **Mode**, **Dark theme**, **Light theme**, **Reduce animations**, and **Chat tabs** (Top, Left, or Right). The menu-bar icon
follows the menu bar, never the theme. **Reduce animations** (`ui.motion`) stills what moves on every page; when unset,
it follows Reduce motion in macOS.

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

Each log holds only today. The days before sit in `logs/archive/<name>-YYYY-MM-DD.log.gz` in the state folder, one file per
log per day (read one with `zless`); older ones go after this many days. The docked **Logs**, **Activity**, and **Sessions** panels list the past days as long. A ticket's checkout that PR Watch keeps nothing else about also goes after this many
days; one with an open PR, a running session, a file you did not commit or a commit on no branch stays.

Key `keep_logs_days`, default `7`. Rule: a whole number of days from 1 to 90.
