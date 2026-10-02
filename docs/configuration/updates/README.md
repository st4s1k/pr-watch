# Settings → Updates

How new releases of PR Watch come in. Back to [Configuration](../README.md) or the [README](../../../README.md).
Updating by hand: [Install → Updating](../../install/README.md).

Open it with ⚙, or the link `#settings/updates`.

![Settings, Updates](settings-updates.png)

### Install updates automatically

Keeps PR Watch up to date without you: a new release installs by itself when it is safe (no review or other update
running), and you get a notification with what changed. With it on, **Check for updates** installs what it finds
at once. Off: the header offers **Update**.

Key `auto_update`, default `false`.

### Show What's new after an update

Opens the list of changes once after each update, with every release since you last saw it. Off: a short note
"Updated to vX" with What's new instead. The box "Don't show this after updates" in What's new turns it off.

Key `update_show_whats_new`, default `true`.

### Look for updates every

How often the watcher looks for a new release, also while paused and in Manual; the dashboard also looks once when
it starts, and a tiny look every 5 min asks whether the release list changed. **Off** turns all of them off;
**Check for updates** still works.

Key `update_check_interval`, default `21600` (6 h), in seconds; `0` is Off. Presets from 5 min to 1 day, or a
number in min or h. A value saved in `config.json` stays until you change it. Rule: at least 5 min, or Off.
