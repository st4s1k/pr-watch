# Settings › General: Updates

How new releases of PR Watch come in. Back to [Configuration](../README.md) or the [README](../../../README.md).
Updating by hand: [Install → Updating](../../install/README.md).

Open Settings with the gear in the top bar and pick **General**. **Install updates automatically** and **Check for updates** live in **General**. **Beta updates**, **Show What's new**, and **Look for updates every** sit in the **General › Advanced** fold.

![Settings, Updates](../general/settings-general.png)

### Install updates automatically

Keeps PR Watch up to date without you: a new release installs by itself, also while sessions work (they go on calling
`pr-watch` and `ticket-workflow`), and you get a notification with what changed. Manual stops the PR checks only: updates still look every
5 min and install by themselves. A release whose download is not attached yet is no update until it is. One that
cannot install now (a running check, local changes, a download that failed, a `config.json` that does not read) is not announced: **Update** says why in
its tooltip and dialog, and it tries again at the next check, within 5 min. With it on,
**Check for updates** installs what it finds at once
([Updates → While a session works](../../using/updates/README.md#while-a-session-works)).
Off: the top bar offers **Update**.

Key `auto_update`, default `false`.

### Beta updates

Get each new version as soon as it is built, before its full tests have run. You may meet a bug first; it is fixed
in a later version. Each version is published first as a beta (a pre-release on GitHub) and becomes a full release
once its full tests pass. Off: only full releases. On: the betas too; **Update**, its dialog and **What's new** say
"beta" next to such a version ("v1.79.0 beta"). Turning it on offers the newest beta at once, from the last look; with
auto-update on it installs at the next look, or press **Check for updates**. Nothing goes back to an older version:
on a beta with it turned off, the next full release newer than yours is your next update. A beta that becomes a full
release brings nothing new to an install already on it. A git checkout follows the same rule for its release tags:
with it off, it takes only a tag whose full release is out on GitHub. When GitHub's release
list cannot be read, it goes by the last list it read, and **Check for updates** says so.

Key `update_beta`, default `false`.

### Show What's new

Opens **What's new** after each update by default. You can also open it anytime by clicking the version in the status bar.

Key `update_show_whats_new`, default `true`.

### Look for updates every

How often the watcher looks for a new release, also in Manual; the dashboard also looks once when
it starts, and a tiny look every 5 min asks whether the release list changed. **Off** turns all of them off;
**Check for updates** still works.

Key `update_check_interval`, default `21600` (6 h), in seconds; `0` is Off. Pick a preset from the dropdown, 5 min to 1 day. A value saved in `config.json` stays until you change it. Rule: at least 5 min, or Off.
