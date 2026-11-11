# Settings → General

Your name on the page, how it looks and moves, and how long a merged PR stays. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/general`.

![Settings, General](settings-general.png)

### Title

The name on the dashboard, in the notifications and on the Desktop app. Change it when you run two copies, or
just to make it yours.

Key `title`, default `PR watch`.

### Theme

How the dashboard, the menu-bar panel and the setup look. Pick a family's wide tile, three to a line: Plain, GitHub, Spring, Ocean
Breeze, Cosmic or Steampunk. Then pick its **Mode**: Light, Dark or Auto, the ones it has. **Auto** shows the family's
Light by day and its Dark by night, as macOS switches. The default is Plain · Auto. The menu-bar icon follows the menu
bar, never the theme. A pick that PR Watch could not keep says so in red under the tiles.

Kept by pr-watch, so the app, the menu-bar panel, a browser tab and the phone show the same theme, also after a
restart. Not in `config.json`: in `<state_dir>/ui.json`. `?theme=<id>` in the address shows one on that page without
keeping it.

### Reduce animations

Stops the pulsing, sweeping and spinning on every page: the review's light, the breathing dot and the drifting line of
a PR's steps, the spinners (a still "…" instead). The clocks still tick. Not set, it follows macOS (System Settings ›
Accessibility › Display › Reduce motion). The switch, On or Off, wins over macOS.

Kept by pr-watch like the theme, so every page agrees: key `motion` in `<state_dir>/ui.json`, `reduce` or `full`. Not
in `config.json`, and it makes no Save.

### Merged PRs stay for

Under **More options**, the fold under Reduce animations (the sidebar's Advanced is another page).

How long a PR that merged stays on the page: others' in the Merged list at the end of All, yours in the
same list at the end of My PRs ([a merged PR](../../using/cards/README.md#a-merged-pr)). × takes one off the
page, a list's Clear all every one of that list; Delete branch deletes its branch on GitHub, after it asks. Off: a
PR leaves the page the moment it merges, and the check reads no merged PRs.

Key `merged_keep`, default `86400` (1 day), in seconds; `0` is Off. Presets from 1 h to 1 week, one of the last three custom
values you saved, or a number in min or h. Rule: at least 1 min, or Off.

### Keep logs for (days)

Each log holds only today. The days before sit in `archive/<name>-YYYY-MM-DD.log.gz` in the state folder, one file per
log per day (read one with `zless`); older ones go after this many days. The Logs sheet, Activity and the Sessions
sheet list the past days as long.

Key `keep_logs_days`, default `7`. Rule: a whole number of days from 1 to 90.
