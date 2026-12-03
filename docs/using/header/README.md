# The header

The top of the dashboard: is the watcher well, how often it checks, and the buttons that start and stop it.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The header on one row: the title, the status, Check now, the picker, the version, the theme, the bell, Settings and Power](header.png)

The page has three areas: the **header**, one row (the title, the status, Check now, the picker, then the header's
buttons and Power), the **main column** (the tab bar and the PR bands) and the **side column** (the links, Review
queue, Repos, Recent).

## The status

The status next to the title says whether the watcher works. Look at it first when the list looks wrong.

- Green **OK · 30 s ago**: counted from the end of the last check, as is the ring and **next in 40 s**. **checking
  now** while a check runs. Outside the working hours **next 08:00**: the time of the next slow check.
- In Manual: the last check's result and age, as in every mode (**OK · 14 h ago**, **no check yet**), with a still
  hand instead of the countdown; after a failed check its age comes next (**3 h ago**). The picker says **manual**.
- Amber: **Paused · can't reach GitHub since 12:36** (or Claude, or both): no network, or the VPN is off. Checks,
  reviews, rebases and the update check wait; PR Watch asks every 30 s and goes on by itself when they answer. There
  is no Pause button: Manual stays the only off switch. This line, the amber banner and the cover show once the drop
  has lasted a minute; a shorter drop shows nothing, and the page keeps its last cards meanwhile.
- Amber: **Can't reach GitHub · VPN?** (no network, or the VPN is off), **GitHub down since 14:02** (GitHub answers
  502–504), **Checking… slow** (a check that runs long), **GitHub error in api, web**, **api: repo not found or no
  access** (renamed, deleted, or not visible to this login) or **api: watch failed**.
- Red: **Stopped** (press **Power on**), **gh not logged in** or **Not installed**.
- Shut down: a red dot, **Shut down**, **since 00:54**, then what is stopped: **no checks · no reviews · no
  updates**, and only when true **api #212 finishing** (a review let finish) and **3 queued**. One line, cut with …
  when long (all of it in the hover); on a phone what is stopped goes on a second line.
- The cards are what the last check read: back at the window they stay sharp, and a check that runs never greys
  them. When the check could read no repo it adds **data from 12:04** (the cards' time), or **page not updated since
  12:04** when the dashboard server stopped.

Click the status (it has a small ▾ after it) to see what the check did. While a check runs it says **checking now ·
step 2 of 4**. In the window, the status bar says **Checking…** at its left until the check answers; a check that fails says why there in red, until its **×** or until a check works.

![The status's panel open under the header: the check's four steps, with what each did](header-check-steps.png)

- A row per step, in the order the check runs them: **Read GitHub** (4 repos at once, a bar per repo),
  **Write the cards**, **Act on each PR** (one line per switch: Auto-rebase, Reviews, Auto-merge, Auto-push, with what it did or
  what it waits for) and **Read Jira** (your tickets, or **not set up**). ✓ done, ● running, ○ waiting; its seconds
  on the right.
- Amber is what needs a look: a switch that waits, a repo whose read failed or ran far over the others.
- **Read GitHub** has a row per repo with a bar where its read ran, on one time scale, and its seconds on the right.
  The bar is split into its calls when it made more than one or tried one again; amber is the slow one. Click a row
  to open it: its calls, each with its seconds (**retried twice** in amber), then every PR of the repo with what
  changed since the last check (**pushed 399ed57**, **unit failed**, **approved**, **conflict with its base**, **new
  reply from james**), or **no change**. A shut row still shows its PRs that changed.
- After a check the panel stays as **Last check**, with the next check's time and **Check now**. Esc or a click
  outside closes it.
- A check that runs past 25 s answers "Check still running: its result shows in Recent", and the check goes on.

When something fails, the actions log gets it once, a "still failing" line at most every 30 minutes, and one
"recovered" line when it works again. [Errors](../errors/README.md) counts it every time.

## How often it checks: the picker

![The picker's menu: the working hours and how often it checks](header-check-menu.png)

The **1m between checks** in the header, right after Check now: the button holds the value, the words "between checks" sit beside it (in Manual they hide). Use it to check more or less often, or only when you ask.
Outside the working hours it says the slower interval in force, in a night tint.

- **manual**: the one way to stop the checks for a while. No PR check by itself, not even at login; only **Check
  now** checks. What it finds notifies as usual, and updates still run on their own schedule. To go back, pick an
  interval: a check starts at once. A pause from an older version is Manual after the update: a strip says so
  once, with a button back to its interval.
- **1m** to **1h**, or any other interval in the **– h –– m** field after them (Enter saves it; under the minimum,
  its rule shows in red). The one in force is lit; one set in ⚙ Settings shows in the field ("2h between checks").
- The next check counts from the end of the last one, with no reload. It saves `check_interval`, like Settings.

**Working hours**, at the top of the same menu: check slower outside them, and keep reviews for the morning.

- Its switch, and with it on the times on the same row (on a narrow phone, under the words): click the hour or the
  minutes, type digits or press ↑ ↓. Enter or leaving the field saves; a wrong time is refused.
- On: two rows, **During hours** and **After hours**, each with its own interval.
- Off: **off: the same at any hour** under it, and one **Time between checks** row.
- Outside the hours: notifications wait (a critical error still notifies), reviews wait for the morning. What you
  press runs at any hour.

## Check now and Power

**Check now** and the picker come right after the status; **Power** is alone at the header's far right, after a
thin line. On a phone, Check now and the picker share one line under the status.

- **Check now**: looks at GitHub right away and says what it found ("api #209: reply from james", "nothing new").
  From the press until that answer the status says **checking now** and its countdown stops (the panel:
  **Checking**). Pressed while a check runs, it checks again right after that one (**checking now · again right
  after**).
- **Power** (an icon alone): red while PR Watch runs. A click asks first, in rows: **Stops** checks · reviews ·
  updates · auto-rebase · notifications; **Keeps** dashboard · logs · errors · settings; **Queued** (only if any:
  they start on Power on); **Running** (only if a review runs: let it **finish** or **stop** it); stays off after a
  restart. Shut down, Power is green: a click powers it on, without asking. Check now and the picker stay in place,
  greyed (their hover: "Shut down: the Power button turns it on"). The dashboard stays open.

Automatic review is on the [Repos](../repos/README.md) heading, for all repos.

**Quit the app.** Quit (⌘Q, the menus, the panel) stops everything as Shut down does, then quits: the watcher, the
review sessions and the dashboard. A running review is named first (Quit / Cancel). Opening the app again powers the
watcher on, unless you had pressed Shut down before: then it stays off until **Power on**.

## On the right

- **Needs you · 2**: shows only while something waits for your decision on My PRs (a finding gone to you, a push
  only you can clear); a click opens the first such card. See [My PRs](../my-prs/README.md).
- **Update**: shows when a new release is out and an update needs you. See [Updates](../updates/README.md).
- **The version** (`v1.50.0`): a click shows **What's new** in it.
- **Buy me a coffee**: how to thank the person who builds PR Watch.
- **The theme button**: a sun, a moon or Auto's half moon, by the theme's mode. One row per theme family, with its Light, Dark or Auto. See [Themes](../themes/README.md).
- **The bell**: notifications on (a bell) or off (a bell with a slash); a click switches at once. A critical error
  still notifies with them off. See below.
- **⚙ Settings**: everything else. See [Configuration](../../configuration/README.md).

Buy me a coffee and Update keep their words while the header's one row has room for them. With less room, the status
drops its second part first (**next in 40 s**, **· again right after**; the tooltip still says it). Then Buy me a
coffee shows its cup alone (its name in the tooltip), then Update its arrow alone (the tooltip names the new
release). A check never puts the buttons on a second row: its longer status drops its second part until it ends.

On a phone, top to bottom: the title, with the version in its top right corner; the header's buttons on one row at
the right; the status across the width; then Check now and the picker.

## Notifications

- A PR opened, pushed or answered, or one of your comments that someone else resolves, is a macOS notification. A
  click opens the PR. The bell in the header turns them off and on.
- When something of pr-watch's own breaks, it tells you too, and again when it works. See
  [Errors](../errors/README.md).
- In the desktop app they come in its name. Turned off for PR Watch in System Settings, they are off.
