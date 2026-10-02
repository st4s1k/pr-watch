# The menu-bar panel

The desktop app's icon in the menu bar, and the small panel it opens: see and act on your PRs without opening the
dashboard. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

<img src="menu-bar-panel.png" alt="The menu-bar panel: the watcher, four count tiles, your turn, the switches and the menu" width="300">

## The icon

- The number is your turn: the PRs waiting for your review pass, less the ones being reviewed now.
- Paused: dimmed, with an amber pause badge in its bottom right corner. Shut down: dimmed, with a red power badge.
- Manual: dimmed, no badge. A red dot top right means a critical error, also next to a badge.
- It changes at once when you press Pause, Resume, Shut down, Power on, Check now, the interval or the hours: in the
  panel, the app's window or a browser tab on this Mac. Otherwise it reads the state every 30 s and when the panel
  opens.
- It follows your menu bar (dark on a light bar), never the dashboard's theme. Its tooltip says the state:
  "PR Watch: paused since 21:50".

## The panel

A click on the icon opens it, in your theme, on the Space you are on (also over a full-screen app). It is small
(300 px) and does its work in place.

- **The first line**, buttons only, always one line: the red power button (it asks first, inside the panel), the
  check menu (**every 1m ▾**, a moon after hours; the working hours are in its menu), then **Check now** and the
  pause icon. Pause asks as on the dashboard (*1 hour* or *until I resume*), inside the panel; paused, it is an amber
  play icon and a click resumes. Paused: Check now is grey. Pressed, the state says "Checking" until it answers.
- **A question** (Pause, Shut down, Stop, Quit while a review runs) opens under the first line, in place of the
  state and the counts: the question, one short line, then its answers as menu rows, Cancel last. ↵ picks the one
  marked ↵, esc or a click outside cancels, ↑ ↓ move between them; Shut down and Quit are red.
- **The state**, between two thin lines: "2 min ago", "Checking", "Paused since 21:50 · until 22:50", "Can't reach …",
  in full, on a second line when long. As the panel opens it says "Updating…" until fresh data comes (3 s at most),
  never an old "data from".
- **Four counts**: **your turn**, **reviewing**, **queued**, **my PRs** (blue while some have open findings). A click
  on one shows its PRs under it; it opens nothing.
- **One line a PR**: repo, title, and its number, failing check, step ("step 3/6"), place ("next", "2nd") or the
  state of its private review ("2 findings", "behind main"). On hover, its card's buttons: **Review now**, **Go
  first**, **Approve**, **Stop**, **Copy prompt**, and **GitHub ↗**. A click on the row opens the PR on GitHub. Past
  5, "+3 more" opens the dashboard. The queued list can be dragged, as on the dashboard.
- A new release, with **Update**.
- **Switches**: **Automatic review**, **Notifications**. A click anywhere on the row flips it.
- **Menu**: **Open the dashboard** (⌘D), **Logs**, **Errors** (the open ones, inside the panel: **Acknowledge**,
  **Copy details**, **‹ Back**), **Settings…** (⌘,), and, in the app, a red **Quit** (⌘Q).
- Shut down: only the green power button, the state and the menu.

Only Open the dashboard, Settings and Logs open a window.

## Every state

![Every state of the panel: empty, each tile picked, Errors inside it, the Shut down question, paused, shut down](menu-bar-panel-states.png)

1. **Empty**: nothing waits for you.
2. **Your turn** picked: the PRs waiting for you.
3. **Reviewing** picked: the pass running now, with its step.
4. **Queued** picked: what reviews next, in order.
5. **My PRs** picked: yours and their private review.
6. **Errors**, inside the panel.
7. **Power**: the question first, as menu rows.
8. **Paused**: no checks until you resume.
9. **Shut down**: nothing runs until Power on.

Taken from the page the panel shows; in the app the menu ends with the red **Quit**.

## The plain menu

A right click (or Control-click) on the icon opens the plain menu: **Open Dashboard**, **Check Now**, **Pause** /
**Resume** (**Power On** while shut down), **Settings…**, **Take the Tour**, **Open at Login** (on from the first
launch), **Uninstall PR Watch…** and **Quit PR Watch (stops watching)**.

Closing the window keeps the app in the menu bar. Quitting it stops everything; opening it again powers the watcher
on (see [The header → Quit the app](../header/README.md#the-controls-row)).
