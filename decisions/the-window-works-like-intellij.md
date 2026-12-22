---
name: the-window-works-like-intellij
date: 2026-11-24
section: product
state: in force
---

# The window works like IntelliJ: views on the left, their panels on the right, no tabs (2026-11-24).

The window has no tab strip. The left icon bar picks the view (PR reviews, My PRs, My tickets), and the view fills the
middle. A right icon bar holds the view's own side panels: the Review queue on PR reviews, Detail on My PRs and My
tickets. Each panel is open by default, and a click on its button hides it or shows it again. The same goes for Repos on
the left.
- A tool button can be dragged to any of the four icon-bar groups: left top, right top, bottom left and bottom right
  (2026-11-24). Each group shows one panel at a time, and panels never stack. Where each button sits is kept.
- Settings is its own window, not a view.
- View and Help are menus in the Mac menu bar, not buttons in the top bar.
- The window shows its name once, in the Mac title bar. The top bar does not repeat it.

Why: trying the egui window on 2026-11-24, the maintainer disliked having everything as tabs and asked for an IntelliJ-style layout. Each view has its own layout, so a tab adds a choice that means nothing. A Mac app keeps its menus in the menu bar, so the top bar's View and Help buttons repeat a place the Mac already gives. This goes with "Each action has one place in the window".

Then (2026-11-26, repos-right): the Repos button is by default the first button of the right icon bar's top group, above Detail.
The Repos side bar is closed by default and opens on its press. Each view still opens its own right panel by default.
The group shows one panel at a time, so Repos swaps the open Detail or Review queue panel and does not stack with it.
A saved layout keeps where the user put Repos, and Reset layout brings the default back. This replaces "The same goes for Repos
on the left" above. Why: on 2026-11-26, the maintainer asked to move the Repos button to the top of the right rail. Built by the item `item-the-repos-button-is-the`.

Then (2026-11-26, popups): Settings, Welcome and Usage open as an egui::Modal inside the main window, not as windows of their own. It has a faded background, no title bar and a fixed size, sits in the centre and cannot be moved. Esc or a click on the faded background closes it. This replaces "Settings is its own window, not a view." above. The UI kit (dev only) stays a window. Why: on 2026-11-26, the maintainer asked why Settings used a real window instead of a centered fixed modal with a faded backdrop. Built by the item `item-settings-welcome-and-usage-open`.

Then (2026-11-30, review-queue): the Review queue stays a right tool panel. It opens by default on PR reviews, and a
queue item in the status bar opens it too. Why: every queue task works there and it drags like every tool. IntelliJ
keeps such lists in tool windows, and a queue on each view would add a new look and code.

Then (2026-12-08, details-view): PR reviews has Detail too. A click on a teammate's PR row, or on a Review queue
row, shows that PR in Detail, as a click does on My PRs. The card under a PR reviews row goes, and its parts move
into Detail. The Review queue still opens first on PR reviews. Detail and the queue share one place and swap, as
Repos does. Why: on 2026-12-06 the maintainer asked for one Details view for any clicked item, on all three views.
Dev chat pick, maintainer away, topic details-view.

Then (2026-12-15, row-detail): Across My PRs, My tickets, and PR reviews, single-clicking a row selects it (updating
Detail if Detail is already open, and keeping My tickets' fold toggle) without popping open a closed Detail pane.
Double-clicking any row that has a Detail view, or clicking its row `Detail` icon button (`28 × 24 px`, left of `Chat`
on My PRs and My tickets, and right of the tag pill on PR reviews), selects the item and opens and focuses Detail. It does not flip My tickets' fold on icon click. Review queue row clicks still open Detail. Why: on 2026-12-15, the maintainer asked for double-click and a row button to open Detail across every list.

Then (2026-12-15, calm defaults): Fresh installs start with `Detail` closed (`right_top.open = None`) and right rail
labels off (`right_labels = false`) so the list opens full-width like GitHub Actions. Saved layouts keep whatever panels
and label toggles the user pinned open. This revises "Each panel is open by default" above (`decisions/calm-lists-and-detail-on-demand-across-the-app.md`).

Then (2026-12-15, terminal): Terminal is a bottom-left tool panel (`Tool::Terminal`, `Pane::Terminal`, last button of `LeftBottom`), following IntelliJ and VS Code conventions. It runs local shell tabs in a PTY (`portable-pty` + `vt100` behind `trait Prw`, zero new crates). It reuses `TabStrip` (`+` new tab, `Folder ▾` picker for watched repos/Home, close `×`). It auto-starts a tab in the selected PR/repo folder or Home when empty, and supports `Clear` buffer and scrollback. It also handles text copy/paste, standard shortcuts, and clean child cleanup on close. Terminal takes the `[>_]` box icon. Sessions and dev `BuildSessions` (violet-tinted in the dev zone) switch to a stacked-cards icon so Sessions means one icon everywhere. This adds an embedded local shell panel without changing `prw attach` for agent sessions. Why: on 2026-12-15, the maintainer added Terminal at bottom-left and gave it the terminal icon. They moved Sessions to stacked cards and approved `~/.pr-watch-dev/mockups/terminal-panel/sheet.png` following IntelliJ and VS Code.

Then (2026-12-22, escape in a field): Escape in a Settings field that saves by itself only ends the typing and shows
the saved value again. A second Escape closes Settings. This narrows "Esc or a click on the faded background closes it"
above. Why: one press did both, so the value put back was never seen. The cost is two presses to close while such a
field has the focus. Dev chat pick.
