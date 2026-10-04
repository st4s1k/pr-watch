# Settings → Updates

How new releases of PR Watch come in. Back to [Configuration](../README.md) or the [README](../../../README.md).
Updating by hand: [Install → Updating](../../install/README.md).

Open it with ⚙, or the link `#settings/updates`.

![Settings, Updates](settings-updates.png)

### Install updates automatically

Keeps PR Watch up to date without you: a new release installs by itself when it is safe (no running review uses what
it changes, no other update running), and you get a notification with what changed. Manual stops the PR checks only: updates still look every
5 min and install by themselves. A release whose download is not attached yet is no update until it is. One that
cannot install now is not announced: **Update** says why in its tooltip and dialog ("Changes the review machinery;
installs by itself when the review of api #212 ends"), naming the jobs that run at that moment, and tries again the
moment one of them ends (a pass, a Stop, a channel closed), else at the next check, within 5 min. With it on,
**Check for updates** installs what it finds at once, unless a running review uses what it changes
([Updates → While a review runs](../../using/updates/README.md#while-a-review-runs)).
Off: the header offers **Update**.

Key `auto_update`, default `false`.

### Show What's new after an update

Opens the list of changes once after each update, with every release since you last saw it. Off: a short note
"Updated to vX" with What's new instead. The box "Don't show this after updates" in What's new turns it off.

Key `update_show_whats_new`, default `true`.

### Look for updates every

How often the watcher looks for a new release, also in Manual; the dashboard also looks once when
it starts, and a tiny look every 5 min asks whether the release list changed. **Off** turns all of them off;
**Check for updates** still works.

Key `update_check_interval`, default `21600` (6 h), in seconds; `0` is Off. Presets from 5 min to 1 day, or a
number in min or h. A value saved in `config.json` stays until you change it. Rule: at least 5 min, or Off.
