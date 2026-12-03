# The menu-bar panel

The desktop app's icon in the menu bar, and the small panel it opens: see and act on your PRs without opening the
dashboard. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

<img src="menu-bar-panel.png" alt="The menu-bar panel: the watcher, four count tiles, your turn, the switches and the menu" width="300">

## The icon

- The number is your turn: the PRs waiting for your review pass, less the ones being reviewed now, and what needs
  your call on My PRs (its menu says *"1 needs your call"*; the panel shows **Needs you · 1** under the status).
- Shut down: dimmed, with a red power badge.
- Manual: dimmed, no badge. A red dot top right means a critical error, also next to a badge.
- It changes at once with every change: a press in the panel, the app's window or a browser tab on this Mac, a
  check that starts or ends, a review, an error. The dashboard tells the app as it happens; while it cannot (it
  restarts), the app reads the state every 30 s.
- It follows your menu bar (dark on a light bar), never the dashboard's theme. Its tooltip says the state:
  "PR Watch: shut down since 21:50".

## The panel

A click on the icon opens it, in your theme, on the Space you are on (also over a full-screen app). It is small
(300 px) and does its work in place.

- **The first line**, buttons only, always one line: the red power button at the left (it asks first, inside the
  panel); at the right one joined shape: the picker (**1m between**, **manual**, a moon after hours), then
  **Check now** at the right edge. Its menu is the dashboard's, small: **Working hours** with its switch and
  times on one row (off: **off: the same at any hour** under it), then **During hours** and **After hours** (hours off: **Time between checks**), each one line:
  **manual 1m 5m 15m 30m 1h** and a **– h –– m** field for any other interval (Enter saves it; under its minimum the
  rule shows in red; the one in force has a green outline). Pressed, Check now makes the state say "Checking" until
  it answers.
- **A question** (Shut down, Stop, Update, more workers, Quit while a review runs) opens under the first line, in place of the
  state and the counts: the question, one short line, then its answers as menu rows, Cancel last. ↵ picks the one
  marked ↵, esc or a click outside cancels, ↑ ↓ move between them; Shut down and Quit are red.
- **The state**, between two thin lines: "2 min ago" (in Manual too), "Checking", "no check yet",
  "Paused · can't reach GitHub since 12:36" (the menu-bar icon dims, as in Manual; both once the drop has lasted a
  minute, a shorter one shows nothing), "Can't reach …", in full, on a second line when long (the dot stays on the first line). As the panel opens it says "Updating…" until fresh data comes (3 s at most),
  never an old "data from". Under it, what needs your call ("2 need your call"); your turn stays in its count.
- **Four counts**: **your turn**, **reviewing**, **queued**, **my PRs** (blue while some need you). A click
  on one shows its PRs under it, headed by its name; the count stays on the tile. It opens nothing.
- **One line a PR**: repo, title, and its number, failing check, step ("step 3/6"), place ("starting" while a free
  worker takes it, "next", "2nd") or the state of its private review ("2 findings", "behind main", "test failed" while a check GitHub requires
  fails and nothing more urgent shows). On hover, its card's buttons: **Review now** (on every row no review runs on), **Go
  first** (while every worker of its queue is busy), **Approve**, **Stop**, **End session**, **Copy prompt**, **Rebase now**, and **GitHub ↗**. A click on the row opens the PR
  on GitHub. A cut title shows in full on hover. Past 5, "+3 more" opens the dashboard. The queued list can be dragged, as on the dashboard.
- A new release, with **Update**.
- **Switches**: **Automatic review**, **Notifications**, **Auto-rebase**, **Private review**. A click
  anywhere on the row flips it, except on its **?**, which says what the switch does on and off, and its default
  (hover or tap).
- **Rebase all behind (2)** in the my PRs caption, while two or more of yours are behind main; it asks in its rows.
- **Menu**: **Open the dashboard** (⌘D), **Logs**, **Errors** (the open ones, inside the panel: **Acknowledge**,
  **Copy details**, **‹ Back**), **Sessions** (how many run, red with the rogue ones: opens the dashboard's
  [Sessions](../activity/README.md#sessions)), **Settings…** (⌘,), and, in the app, a red **Quit** (⌘Q).
- Shut down: only the green power button, the state and the menu.

Only Open the dashboard, Sessions, Settings and Logs open a window.

## Every state

![Every state of the panel: empty, each tile picked, Errors inside it, the Shut down question, Manual, shut down](menu-bar-panel-states.png)

1. **Empty**: nothing waits for you.
2. **Your turn** picked: the PRs waiting for you.
3. **Reviewing** picked: the pass running now, with its step.
4. **Queued** picked: what reviews next, in order.
5. **My PRs** picked: yours and their private review.
6. **Errors**, inside the panel.
7. **Power**: the question first, as menu rows.
8. **Manual**: only Check now checks.
9. **Shut down**: nothing runs until Power on.

Taken from the page the panel shows; in the app the menu ends with the red **Quit**.

The panel explains itself once, at its first open: the tour's **Menu-bar panel** chapter. Take it again from
**Take the Tour** (see [The tour](../tour/README.md)).

## The plain menu

A right click (or Control-click) on the icon opens the plain menu: **Open Dashboard**, **Check Now**, **Power On**
(while shut down), **Settings…**, **Take the Tour**, **Open at Login** (on from the first
launch), **Uninstall PR Watch…** and **Quit PR Watch (stops watching)**.

Closing the window keeps the app in the menu bar. Quitting it stops everything; opening it again powers the watcher
on (see [The header → Quit the app](../header/README.md#check-now-and-power)).

## In the new window

`prw window` draws the icon and the panel itself. The icon sits under one fixed name, `PRWatchStatusItem`, so macOS keeps
its place. Both read `GET /api/panel`. That is every ten seconds while the panel is shut and every two while it is open.

The new panel has the power button (it asks first), the interval's presets and Check now. It has the state, a waiting release with Update, the four tiles
with their first five PRs and the four switches. The rows are Open PR Watch, Logs, Errors, Sessions, Settings… and Quit. A
click on a PR opens it on GitHub, and "+3 more" opens the pane.

Closing the window hides it and the app goes on from the menu bar, with the icon and the panel. The panel's Open PR Watch
and a click on the Dock icon show the window again, and Quit ends the app. The window's top bar has the same Power button
(it asks first) and the check interval's choices (**Every**). The bell turns notifications on or off. The state beside
**Check now** opens the check's steps, the version opens **What's new**, and the moon picks the theme. A note under the bar
says when a pause from before has become Manual (**OK**, **Back to 5 min**), and a banner says when the config has a typo, the
watcher runs from another copy (**Run it from here**) or GitHub cannot be reached.

It does not have these yet. The buttons on a row's hover. Working hours and a typed interval in the
picker. Errors inside the panel. The plain menu and the number on the dock.
