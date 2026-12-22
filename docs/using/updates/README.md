# Updates

How a new version of PR Watch reaches you, from the dashboard: a button, or by itself. Back to
[Using the dashboard](../README.md) · the [README](../../../README.md). The whole story, also for a git checkout:
[Install → Updating](../../install/README.md#updating).

![The update dialog: what changed, then Update now](../../install/dashboard-update.png)

## The parts

- **Update**, green, in the top bar: shows when a new release is out and nothing installs it: not while an update
  installs, and with auto-update on only when it cannot install by itself. Its
  tooltip names the release, with one notification. A click shows what changed in every release after yours, then **Update now** or **Cancel**. With
  auto-update on, a release that did not install by itself says why and when it tries again ("Not installed by
  itself: the download failed · next try 14:35").
  It sits beside Check now: with auto-update on, a green download icon,
  "v1.261.17 available" and the reason in grey ("· Uncommitted changes: commit or stash them first."), and nothing when the release installs by
  itself; with auto-update off, the Update button. A click opens "Update available" with the notes, formatted (bullets, bold and code), and **Update now**.
- **Check for updates**, in Settings › **General**: looks now. With auto-update on it installs what it finds at
  once, when that is safe; when not, it says why and the Update button stays: "v1.57.0 found · not installed now:
  Uncommitted changes: commit or stash them first.".
- **The version** in the status bar, bottom right (`v1.50.0`): a click shows **What's new** in it. Its tooltip says
  *"What's new in version 1.50.0"*.
- **Auto-update**: Settings › **General** ([Updates](../../configuration/updates/README.md)) › **Install updates
  automatically**. Off by default. On, a new release installs by itself, also in Manual, also while sessions work
  (below).
- **Beta updates**: Settings › **General** ([Updates](../../configuration/updates/README.md#beta-updates)) › **Beta updates**.
  Off by default: only versions whose full tests passed. On, each new version comes as soon as it is built, and
  **Update**, its dialog and **What's new** say "beta" next to it ("v1.79.0 beta").

## While a session works

An update installs at once, also while reviews, fixes and other sessions work. They go on calling the new `pr-watch` and `ticket-workflow`: their
words and flags keep their old forms, and a test stops a release that removes or renames one a session was told to
use. The app restarts and the cards show each session's step again. A running check is the one thing an update waits
for, up to 5 minutes: the swap never happens under it. Local changes to the copy, or commits of its own that are not
in the release, still refuse the update, with the reason.

## When it looks

When the dashboard starts, then every 6 hours, and a quick look every 5 minutes and right after the Mac wakes. A new
release shows within 5 minutes. Manual stops the PR checks only: updates still look every 5 min and install by
themselves when auto-update is on.

## The restart

While it installs, the dialog says **Installing the new version…**. The single app process swaps itself in Applications and relaunches
within seconds once the old one has gone, with its window only if
it was open. Two copies that run from one app (`PR_WATCH_CONFIG`) both come back at once, and a copy whose window was hidden stays hidden.

The app always runs the code on disk, never a mix of old and new. PR Watch runs as one process.

## What's new

![What's new: the version, its date and its changes](updates-whats-new.png)

Click the version in the status bar to open **What's new** with the current version's notes.

It shows that one version. **Close** closes it.

After an update it opens by itself, once, with every release since the one you last saw (at most 30). It waits while
Settings or another dialog is open and while you type, and it never brings PR Watch to the front. **Close** or Esc marks
them as seen. If you quit PR Watch while it is open, it opens again at the next start.

Tick **Don't show this after updates** before you press **Close**, and it no longer opens by itself. **Show What's new**
in Settings › General turns it back on, for the updates after that.
