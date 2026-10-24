# Updates

How a new version of PR Watch reaches you, from the dashboard: a button, or by itself. Back to
[Using the dashboard](../README.md) · the [README](../../../README.md). The whole story, also for a git checkout:
[Install → Updating](../../install/README.md#updating).

![The update dialog: what changed, then Update now](../../install/dashboard-update.png)

## The parts

- **Update**, green, in the header: shows when a new release is out and nothing installs it: not while an update
  installs (the version's tooltip says so), and with auto-update on only when it cannot install by itself. Its
  tooltip names the release, with one notification. A click shows what changed in every release after yours, then **Update now** or **Cancel**. With
  auto-update on, a release that waits to install by itself says why: "Changes the review machinery; installs by
  itself when the review of api #212 ends, or press Update to install now". It names the jobs that run at that
  moment, never the ones that ran when it began to wait, and installs the moment the last one ends (a pass ends, a
  Stop), not at the next look. With none left, **Update** says "Nothing runs now: installing" and
  installs.
- **Check for updates**, in the links at the top of the side column: looks now. With auto-update on it installs what it finds at
  once, when that is safe; when not, it says why and the Update button stays: "v1.57.0 found · not installed now: it
  changes the review machinery while the review of api #212 runs · it installs when that ends, or press Update".
- **The version** in the header (`v1.50.0`): a click shows **What's new** in it. A dot after it: auto-update is on.
- **Auto-update**: ⚙ Settings → [Updates](../../configuration/updates/README.md) → **Install updates
  automatically**. Off by default. On, a new release installs by itself, also in Manual. It waits only while a
  running review uses what it changes (below).
- **Beta updates**: ⚙ Settings → [Updates](../../configuration/updates/README.md#beta-updates) → **Beta updates**.
  Off by default: only versions whose full tests passed. On, each new version comes as soon as it is built, and
  **Update**, its dialog and **What's new** say "beta" next to it ("v1.79.0 beta").

## While a review runs

A release that changes only the app (the dashboard, the app itself) installs at once, also while reviews run: the app
restarts and the cards show each review's step again. A release that changes the review machinery (`bin/`,
`skills/`) waits while a job runs: a review, a private review, a conflict pass, a failing-check pass, a recheck, a review run by
hand. **Update** then asks first:

![Update to v1.57.0? Changes, Running, finish or stop](update-jobs.png)

- **finish on v1.56.1** (the default): the update installs now. Each running review ends on the old version's files,
  kept in the state folder (`app-old/<version>/`) until it ends. A review run by hand goes on with the new files: its
  row says so. The installed skills take the new release at once.
- **stop**: the running passes stop as **Stop** on their cards; **Review now** starts them again on the new version.

The menu-bar panel asks the same in its rows: **Update, finish on v1.56.1** (↵), **Update and stop the reviews**,
**Cancel**.

## When it looks

When the dashboard starts, then every 6 hours, and a quick look every 5 minutes and right after the Mac wakes. A new
release shows within 5 minutes. Manual stops the PR checks only: updates still look every 5 min and install by
themselves when auto-update is on.

## The restart

Right before the swap, the page says **Updating to v1.51.0 · the app restarts by itself to finish**. The download,
its checks and a wait for running reviews never cover the page: a release that waits says so on Update. The app swaps
itself in Applications and restarts within seconds; the page reloads on its own. A checkout restarts its dashboard.

The dashboard always runs the code on disk, never a mix of old and new: the update tells it once the new files are in
place, and it restarts as soon as the update is done (never before). It also restarts by itself at its next request
and every 15 s when that code changed, also with no page open and while phone access is on. Opening the app never
reuses a dashboard on older code: it stops that one and starts the new one on the same port. The review timer starts
again on the new code before its next turn.

## What's new

![What's new after an update: the releases since your version, and Don't show this after updates](updates-whats-new.png)

After an update, **What's new** opens by itself, once, with every release since the one it last showed you. It waits
while Settings, a dialog or the tour is open, and never brings the app to the front.

- **Close** marks it seen. pr-watch keeps that in its state folder (`ui.json`), so a dashboard that came back on
  another port still knows it.
- **Earlier releases**, at the end: five older releases a click, also in the one the version opens.
- An update's row in [Recent](../recent/README.md) or in [Activity](../activity/README.md) opens What's new at the
  release it installed.
- **Don't show this after updates**: a short note "Updated to v1.51.0" instead, with What's new. ⚙ Settings →
  Updates → **Show What's new after an update** turns it back on.
