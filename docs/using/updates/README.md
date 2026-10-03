# Updates

How a new version of PR Watch reaches you, from the dashboard: a button, or by itself. Back to
[Using the dashboard](../README.md) · the [README](../../../README.md). The whole story, also for a git checkout:
[Install → Updating](../../install/README.md#updating).

![The update dialog: what changed, then Update now](../../install/dashboard-update.png)

## The parts

- **Update**, green, in the header: shows only when a new release is out (its tooltip names it), with one
  notification. A click shows what changed in every release after yours, then **Update now** or **Cancel**. With
  auto-update on, a release that waits to install by itself says why: "Not installed by itself: a review is running
  · next try 03:09".
- **Check for updates**, at the right of the tabs row: looks now. With auto-update on it installs what it finds at
  once, when that is safe; when not (a review or another update runs), it says why and the Update button stays.
- **The version** in the header (`v1.50.0`): a click shows **What's new** in it. A dot after it: auto-update is on.
- **Auto-update**: ⚙ Settings → [Updates](../../configuration/updates/README.md) → **Install updates
  automatically**. Off by default. On, a new release installs by itself, also in Manual, never while
  a review runs.

## When it looks

When the dashboard starts, then every 6 hours, and a quick look every 5 minutes and right after the Mac wakes. A new
release shows within 5 minutes. Manual stops the PR checks only: updates still look every 5 min and install by
themselves when auto-update is on.

## The restart

While it installs, the page says **Updating to v1.51.0 · the app restarts by itself to finish**. The app swaps itself
in Applications and restarts within seconds; the page reloads on its own. A checkout restarts its dashboard.

## What's new

![What's new after an update: the releases since your version, and Don't show this after updates](updates-whats-new.png)

After an update, **What's new** opens by itself, once, with every release since the version you last saw. It waits
while Settings, a dialog or the tour is open, and never brings the app to the front.

- **Close** marks it seen.
- **Don't show this after updates**: a short note "Updated to v1.51.0" instead, with What's new. ⚙ Settings →
  Updates → **Show What's new after an update** turns it back on.
