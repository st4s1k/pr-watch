# Updates

How a new version of PR Watch reaches you, from the dashboard: a button, or by itself. Back to
[Using the dashboard](../README.md) · the [README](../../../README.md). The whole story, also for a git checkout:
[Install → Updating](../../install/README.md#updating).

![The update dialog: what changed, then Update now](../../install/dashboard-update.png)

## The parts

- **Update**, green, in the header: shows when a new release is out and nothing installs it: not while an update
  installs (the version's tooltip says so), and with auto-update on only when it cannot install by itself. Its
  tooltip names the release, with one notification. A click shows what changed in every release after yours, then **Update now** or **Cancel**. With
  auto-update on, a release that did not install by itself says why and when it tries again ("Not installed by
  itself: the download failed · next try 14:35").
  The new window shows the same in its top bar, beside Check now: with auto-update on, a green download icon,
  "v1.261.17 available" and the reason in grey ("· Uncommitted changes: commit or stash them first."), and nothing when the release installs by
  itself; with auto-update off, the Update button. A click opens "Update available" with the notes, formatted (bullets, bold and code), and **Update now**.
- **Check for updates**, in the links at the top of the side column: looks now. With auto-update on it installs what it finds at
  once, when that is safe; when not, it says why and the Update button stays: "v1.57.0 found · not installed now:
  Uncommitted changes: commit or stash them first.".
- **The version** in the header (`v1.50.0`): a click shows **What's new** in it. A dot after it: auto-update is on.
- **Auto-update**: ⚙ Settings → [Updates](../../configuration/updates/README.md) → **Install updates
  automatically**. Off by default. On, a new release installs by itself, also in Manual, also while sessions work
  (below).
- **Beta updates**: ⚙ Settings → [Updates](../../configuration/updates/README.md#beta-updates) → **Beta updates**.
  Off by default: only versions whose full tests passed. On, each new version comes as soon as it is built, and
  **Update**, its dialog and **What's new** say "beta" next to it ("v1.79.0 beta").

## While a session works

An update installs at once, also while reviews, fixes and other sessions work. They go on calling the new `prw`: its
words and flags keep their old forms, and a test stops a release that removes or renames one a session was told to
use. The app restarts and the cards show each session's step again. A running check is the one thing an update waits
for, up to 5 minutes: the swap never happens under it. Local changes to the copy, or commits of its own that are not
in the release, still refuse the update, with the reason.

## When it looks

When the dashboard starts, then every 6 hours, and a quick look every 5 minutes and right after the Mac wakes. A new
release shows within 5 minutes. Manual stops the PR checks only: updates still look every 5 min and install by
themselves when auto-update is on.

## The restart

Right before the swap, the page says **Updating to v1.51.0 · the app restarts by itself to finish**. The download,
its checks and a wait for a running check never cover the page: a release that waits says so on Update. The app swaps
itself in Applications and restarts within seconds: `prw serve` restarts itself and opens the app again once the old
one has gone, with its window only if it was open. The page reloads on its own. A checkout restarts its dashboard.

The dashboard always runs the code on disk, never a mix of old and new: the update tells it once the new files are in
place, and it restarts as soon as the update is done (never before). `prw serve` restarts itself, and the app opens again within seconds of its exit. Opening the app never
reuses a dashboard on older code: it stops that one and starts the new one on the same port.

## What's new

![What's new after an update: the releases since your version, and Don't show this after updates](updates-whats-new.png)

After an update, **What's new** opens by itself, once, with every release since the one it last showed you. It waits
while Settings, a dialog or the tour is open, and never brings the app to the front.

- **Close** marks it seen. pr-watch keeps that in its state folder (`pr-watch.db`), so a dashboard that came back on
  another port still knows it.
- **Earlier releases**, at the end: five older releases a click, also in the one the version opens.
- An update's row in [Recent](../recent/README.md) or in [Activity](../activity/README.md) opens What's new at the
  release it installed.
- **Don't show this after updates**: a short note "Updated to v1.51.0" instead, with What's new. ⚙ Settings →
  Updates → **Show What's new** turns it back on.
