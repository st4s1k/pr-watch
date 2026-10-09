# The pulse page

A page to keep open on a second screen: what moved today, each repo's main, and who waits longest. It is live and
has no buttons. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The pulse page: what moved since 08:30 on top, Today's moves on the left, Repos and Waiting longest on the right](pulse.png)

**Pulse**, at the left of the header's buttons, opens it in a new browser window. The Mac app shows it in its own
window. **‹ Dashboard**, at its top left, brings the dashboard back as it was, in the app and in a browser. In the app,
**View → Dashboard** (⌘1), a click on a line, **Settings** or the menu-bar panel's **Open the dashboard** bring it
back too. The address `#pulse` opens it too. It updates by itself after each check of the watcher.

- **Since 09:10**, on top: what moved since your last visit to the dashboard on this Mac, *"3 new · 5 pushed ·
  4 reviewed · 2 merged · 1 went red"*. A click on a word lists its moves under the line; a second click folds them.
  Before the day's first visit it counts from the start of your working hours (from midnight while they are off).
  The pulse page itself, your phone and the window the pulse page opens for its cards are no visit.
- **Today**, on the left: every move of the day, newest first, with its icon, *"api #312 approved by you"*, and its
  time: a PR new, pushed, reviewed, approved, merged or closed, its checks red or green again, main red or green
  again.
- **Repos**, on the right: one line per repo, *"main green · 2 open · oldest 4 h"*, or *"main red since 14:02 ·
  4 open · 1 red"* in red. Your own PRs count with the others; a red PR takes the place of the oldest wait.
- **Waiting longest**: the 3 PRs with no move for the longest that wait on someone (your turn, ready for your
  approval, the author's turn), *"web #81 · author's turn · no move 3 d"*.

A click on a line opens its card in the dashboard, in a window of its own: the same window each time. A repo's line
opens its tab. **live · checked 14:30**, at the top right, says when the last check ended; **not live** while the
page cannot reach PR Watch. On a phone, the parts stack in one column.
