# The menu-bar panel

The desktop app's icon in the menu bar, and the small panel it opens: see and act on your PRs without opening the
window. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

<img src="menu-bar-panel.png" alt="The menu-bar panel: the watcher, four count tiles, needs you, the switches and the menu" width="300">

## The icon

- The number is what needs you: the PRs waiting for your review pass, less the ones being reviewed now, and what
  needs your call on My PRs (its menu says *"1 needs your call"*).
- Shut down: dimmed, with a red power badge.
- Manual: dimmed, no badge. A red dot top right means a critical error, also next to a badge.
- It changes at once with every change: a press in the panel or the app's window, a
  check that starts or ends, a review, an error.
- It follows your menu bar (dark on a light bar), never the window's theme. Its tooltip says the state:
  "PR Watch: shut down since 21:50".

## The panel

A click on the icon opens it, in your theme, on the Space you are on (also over a full-screen app). It is small
(300 px) and does its work in place.

- **The first line** shows the status dot and short age on the left, beside the interval pill (**Manual** to 1 hour,
  or the moon and `until HH:MM` outside working hours) and **Check now** on the right. Longer status messages and errors
  wrap in full on a line below. Pressed, Check now makes the state say "Checking" until it answers.
- **A question** (Shut down, or Quit while a review runs) opens under the first line, in place of the state and the
  counts: the question, one short line, then its answers as rows.
- **Count tiles**: **needs you**, **reviewing**, and **queued** in base PR Watch, with a fourth **my PRs** tile in PR Watch Plus (blue while some need you). A click
  on one shows its PRs under it, headed by its name; the count stays on the tile. It opens nothing.
- **One line a PR**: repo, title, and its number, failing check, step ("Step N of M · <what>" or "Starting in the
  background"), place ("1st in the queue", "2nd in the queue", or "Waits in the queue") or the state of its private
  review ("2 findings", "behind main", or the card's state word in red when a required check fails). A click on the row
  opens the PR on GitHub. A cut title shows in full on hover. Past 5, "+3 more" opens it in the window.
- A new release, with **Update**.
- **Switches**: **Auto review**, **Notifications**, and **Working hours** (with its time range). **Auto-rebase**
  and **Private review** stay in Settings › **My PRs**.
- **Menu**: **Open PR Watch**, then **Errors** (with a count badge), **Sessions**, and **Logs**, then **Settings…**.
  Each row opens the window there.
- **Footer**: **Shut down** (or **Power on** while shut down) on the left and **Quit PR Watch** on the right. Both keep
  their in-place confirmation.
- Shut down: the status line, the update row when a release waits, the menu, and the footer.

## Every state

![Every state of the panel, from empty, each tile picked, the Shut down question, Manual, shut down](menu-bar-panel-states.png)

1. **Empty**: nothing waits for you.
2. **Needs you** picked: the PRs waiting for you.
3. **Reviewing** picked: the pass running now, with its step.
4. **Queued** picked: what reviews next, in order.
5. **My PRs** picked *(PR Watch Plus)*: yours and their private review.
6. **Power**: the question first, as menu rows.
7. **Manual**: only Check now checks.
8. **Shut down**: nothing runs until Power on.

## The plain menu

A right click (or Control-click) on the icon opens the plain menu: **Update to vX.Y.Z…** (first while an update waits),
**Open PR Watch**, **Check Now**, **Power On** (while shut down), **Settings…**, **Open at Login** (on from the first
launch), **Uninstall PR Watch…** and **Quit PR Watch (stops watching)**.

Closing the window keeps the app in the menu bar. Quitting it stops everything; opening it again powers the watcher
on (see [The header → Quit the app](../header/README.md#check-now-and-power)).

## In the new window

The single app process draws the menu-bar icon and panel in-process with no local HTTP server. The icon sits under one fixed name, `PRWatchStatusItem`, so macOS keeps
its place. Both refresh in-process every ten seconds while the panel is shut and every two while it is open.

The panel has the status dot, age, interval pill, and Check now on the first line. It has a waiting release with Update,
the count tiles (three in base PR Watch, four with **my PRs** in PR Watch Plus) with their first five PRs, and three quick switches (Auto review, Notifications, and Working hours).
The grouped menu holds Open PR Watch, Errors, Sessions, Logs, and Settings…, above a footer with Shut down (or Power on)
and Quit PR Watch. A click on a PR opens it on GitHub, and "+3 more" opens the pane.

Closing the window hides it and the app goes on from the menu bar, with the icon and the panel. The panel's Open PR Watch
and a click on the Dock icon show the window again, and Quit ends the app. The window's top bar has the same Power button
(it asks first) and the check interval's choices (**Every**). The bell turns notifications on or off. The state beside
**Check now** opens the check's steps, the version in the status bar opens **What's new**, and the moon picks the theme. A banner under the bar says when the config has a typo or GitHub cannot be reached.

The app also has the plain menu and the number on its Dock icon.
