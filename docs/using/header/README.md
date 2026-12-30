# The header

The top bar of the window: is the watcher well, how often it checks, and the buttons that start and stop it.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The top bar on one row, with the last check, the interval, Check now, Status, Load, the theme, the bell, Settings and Power](header.png)

The window has the **top bar** (the status, the picker, Check now, then the buttons and Power), the **status bar** at the
bottom (a failure at its left, the version at its right) and the panels you open from the two icon bars.

## The status

The status at the left of the top bar says whether the watcher works. Look at it first when the list looks wrong.

- Green **just now** or **2 min ago**: the age of the last check, counted from its end. **Checking** while a check runs.
  Before the first one, **no check yet**. There is no countdown.
- In Manual: the same, the last check's result and age. The picker says **Manual**.
- Amber: **Can't reach GitHub · VPN?** with its time (no network, VPN off, or GitHub answers 502 to 504). Checks, reviews, rebases and
  the update check wait; PR Watch asks every 30 s and goes on by itself when GitHub answers. In Manual it asks too. The
  line then goes away, and PRs still wait for **Check now**. There is no Pause button:
  Manual stays the only off switch. This line, the amber banner and the cover show once the drop has lasted a minute; a
  shorter drop shows nothing, and the window keeps its last cards meanwhile. When you watch more than one GitHub server
  and only one cannot be reached, checks go on for the other servers and an amber banner names the unreachable server.
- Red: **Last check failed** when the last check could not complete. GitHub errors show in the banner below.
- Shut down: a red dot, **Shut down since 00:54**.
- The cards are what the last check read: back at the window they stay sharp, and a check that runs never greys
  them. When the check could read no repo, a red line over the list says why, with when the cards were last read.

Click the status to see what the check did. While a check runs it says **Checking · step 2 of 4**. The status bar says **Checking…** at its left until the check answers; a check that fails says why there in red, until its **×** or until a check works.

![The status's panel open under the top bar: the check's steps, with what each did](header-check-steps.png)

- Each check runs **Read GitHub**, **Act on each PR**, **Read Jira**, and **Read Slack** in that order.
  **Read GitHub** reads 6 repos at once with a bar per repo. **Act on each PR** lists each switch (Auto-rebase,
  Reviews, Auto-merge, Auto-push) with what it did or waits for. **Read Jira** shows your tickets or **not set up**,
  and **Read Slack** shows mentions and linked threads or **off**. A green dot is done, a blue dot is running, a ring
  is waiting, and a red dot failed, with its seconds on the right.
- A rebase, a push or a session start goes on after the check ends. Its line says **started**, and the result comes in
  Recent. The next check reads that PR's facts and leaves the PR alone until the work ends.
- Amber is what needs a look: a switch that waits, a repo whose read failed or ran far over the others.
- **Read GitHub** has a line per repo with a bar where its read ran, on one time scale; amber is a slow one. The lines
  do not open.
- Under the steps are a line about the next check and **Check now**. Esc or a click outside closes the panel.
- A check that runs past 25 s answers "Check still running: its result shows in Recent", and the check goes on.

When something fails, the actions log gets it once, a "still failing" line at most every 30 minutes, and one
"recovered" line when it works again. [Errors](../errors/README.md) counts it every time.

## How often it checks: the picker

![The picker's menu: how often it checks](header-check-menu.png)

The **Every** dropdown in the top bar, right after the status. Use it to check more or less often, or only when you
ask.

- **Manual**: the one way to stop the checks for a while. No PR check by itself, not even at login; only **Check
  now** checks. What it finds notifies as usual, and updates still run on their own schedule. To go back, pick an
  interval: a check starts at once.
- The other choices run up to **1 h**. The popover also has **Working hours**, **From** and **To**, and presets for
  **Inside hours** and **After hours** (the same settings as
  [Settings › General](../../configuration/checking/README.md)). Outside working hours, the picker shows a moon icon.
- The next check counts from the end of the last one. It saves `check_interval`, like Settings.

## Check now and Power

**Check now** and the picker come right after the status; **Power** is alone at the top bar's far right, after a
thin line.

- **Check now**: looks at GitHub right away. From the press until the answer the status says **Checking** and the
  button is greyed. A check that works says nothing more.
- **Update**: sits beside **Check now** when a new release is out and an update needs you. See [Updates](../updates/README.md).
- **Power** (an icon alone): red while running and green while shut down. A click asks first, **Shut down PR Watch?**, with one sentence and its
  buttons. While a review runs, the buttons let it finish or stop it. Shut down, a click powers it on without asking.
  The picker is hidden while shut down. The window stays open.

Auto review is on the [Repos](../repos/README.md) panel, for all repos.

**Quit the app.** Quit (⌘Q, the menus, the panel) stops everything as Shut down does, then quits: the watcher, the
review sessions and the window. A running review is named first (Quit / Cancel). From the app's `bin/` folder or a checkout, `bin/ticket-workflow quit` does the same without asking and returns once the app stops. Opening the app again powers the
watcher on, unless you had pressed Shut down before: then it stays off until **Power on**.

## On the right

- **Load** and **Status**: the Mac's load, and a count of open errors, stuck sessions and a failed read of Jira.
- **The theme button**: a moon; it opens the themes. See [Themes](../themes/README.md).
- **The bell**: notifications on (a bell) or off (a bell with a slash); a click switches at once. A critical error
  still notifies with them off. See below.
- **⚙ Settings**: everything else. See [Configuration](../../configuration/README.md).

The version (`v1.50.0`) is in the status bar, at the bottom right: a click shows **What's new** in it.

## Notifications

- A new comment or answer, an approval, a merge, a close and a required check that turns red are each a macOS
  notification. They come for your own PRs and for those you review or are asked to review. A click opens the PR.
  The bell in the top bar turns them off and on.
- When something of pr-watch's own breaks, it tells you too, and again when it works. See
  [Errors](../errors/README.md).
- In the desktop app they come in its name. Turned off for PR Watch in System Settings, they are off.
