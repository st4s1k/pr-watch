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

- **The first line**, buttons only: the red power button at the left (it asks first, inside the panel); at the right
  the interval dropdown (**Manual** to 1 hour) and **Check now**. Pressed, Check now makes the state say "Checking"
  until it answers.
- **A question** (Shut down, or Quit while a review runs) opens under the first line, in place of the state and the
  counts: the question, one short line, then its answers as rows.
- **The state**, between two thin lines: "2 min ago" (in Manual too), "Checking", "no check yet",
  "Can't reach GitHub · VPN?" (the menu-bar icon dims, as in Manual; both once the drop has lasted a
  minute, a shorter one shows nothing), then a line about what waits for you.
- **Four counts**: **needs you**, **reviewing**, **queued**, **my PRs** (blue while some need you). A click
  on one shows its PRs under it, headed by its name; the count stays on the tile. It opens nothing.
- **One line a PR**: repo, title, and its number, failing check, step ("step 3/6"), place ("starting" while a free
  worker takes it, "next", "2nd") or the state of its private review ("2 findings", "behind main", "test failed" while a check GitHub requires
  fails and nothing more urgent shows). A click on the row opens the PR
  on GitHub. A cut title shows in full on hover. Past 5, "+3 more" opens it in the window.
- A new release, with **Update**.
- **Switches**: **Automatic review**, **Notifications**, **Auto-rebase**, **Private review of my PRs**.
- **Menu**: **Open PR Watch**, **Logs**, **Errors** (with the count of open ones), **Sessions**, **Settings…** and
  **Quit PR Watch**. Each of the first five opens the window there.
- Shut down: only the power button, the state and the menu.

## Every state

![Every state of the panel, from empty, each tile picked, the Shut down question, Manual, shut down](menu-bar-panel-states.png)

1. **Empty**: nothing waits for you.
2. **Needs you** picked: the PRs waiting for you.
3. **Reviewing** picked: the pass running now, with its step.
4. **Queued** picked: what reviews next, in order.
5. **My PRs** picked: yours and their private review.
6. **Power**: the question first, as menu rows.
7. **Manual**: only Check now checks.
8. **Shut down**: nothing runs until Power on.

## The plain menu

A right click (or Control-click) on the icon opens the plain menu: **Open PR Watch**, **Check Now**, **Power On**
(while shut down), **Settings…**, **Open at Login** (on from the first
launch), **Uninstall PR Watch…** and **Quit PR Watch (stops watching)**.

Closing the window keeps the app in the menu bar. Quitting it stops everything; opening it again powers the watcher
on (see [The header → Quit the app](../header/README.md#check-now-and-power)).

## In the new window

The single app process draws the menu-bar icon and panel in-process with no local HTTP server. The icon sits under one fixed name, `PRWatchStatusItem`, so macOS keeps
its place. Both refresh in-process every ten seconds while the panel is shut and every two while it is open.

The new panel has the power button (it asks first), the interval's presets and Check now. It has the state, a waiting release with Update, the four tiles
with their first five PRs and the four switches. The rows are Open PR Watch, Logs, Errors, Sessions, Settings… and Quit. A
click on a PR opens it on GitHub, and "+3 more" opens the pane.

Closing the window hides it and the app goes on from the menu bar, with the icon and the panel. The panel's Open PR Watch
and a click on the Dock icon show the window again, and Quit ends the app. The window's top bar has the same Power button
(it asks first) and the check interval's choices (**Every**). The bell turns notifications on or off. The state beside
**Check now** opens the check's steps, the version in the status bar opens **What's new**, and the moon picks the theme. A note under the bar
says when a pause from before has become Manual (**OK**, **Back to 5 min**), and a banner says when the config has a typo, the
watcher runs from another copy (**Run it from here**) or GitHub cannot be reached.

The app also has the plain menu and the number on its Dock icon.
