# The header and controls

The top of the dashboard: is the watcher well, how often it checks, and the buttons that start and stop it.
Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The header: the title, the health chip, the version, the theme and Settings; under it the controls row](header.png)

## The health chip

The chip next to the title says whether the watcher works. Look at it first when the list looks wrong.

- Green **OK · 30 s ago**: counted from the end of the last check, as is the ring and **next in 40 s**. **checking
  now** while a check runs.
- In Manual: **Manual · press Check now · last check Sat 14:41**, with a still hand instead of the countdown. Outside the working
  hours: **after hours**, with a moon.
- Amber: **Can't reach GitHub · VPN?** (no network, or the VPN is off), **GitHub down since 14:02** (GitHub answers
  502–504), **Checking… slow** (a check that runs long), **GitHub error in api, web**, **api: repo not found or no
  access** (renamed, deleted, or not visible to this login) or **api: watch failed**.
- Red: **Stopped** (press **Power on**), **gh not logged in** or **Not installed**. Grey: **Off since Sat 03:11**
  after Shut down.
- The cards are what the last check read: back at the window they stay sharp, and a check that runs never greys
  them. When the check could read no repo it adds **data from 12:04** (the cards' time), or **page not updated since
  12:04** when the dashboard server stopped.

When something fails, the actions log gets it once, a "still failing" line at most every 30 minutes, and one
"recovered" line when it works again. [Errors](../errors/README.md) counts it every time.

## How often it checks: the check menu

![The chip's check menu: the working hours and how often it checks](header-check-menu.png)

The small **every 1m ▾** at the end of the chip. Use it to check more or less often, or only when you ask.

- **manual**: the one way to stop the checks for a while. No PR check by itself, not even at login; only **Check
  now** checks. What it finds notifies as usual, and updates still run on their own schedule. To go back, pick an
  interval: a check starts at once. A pause from an older version is Manual after the update: a strip says so
  once, with a button back to its interval.
- **1 min** to **1 hour**. It shows the interval in force, also one set in ⚙ Settings ("every 2m").
- The next check counts from the end of the last one, with no reload. It saves `check_interval`, like Settings.

**Working hours**, at the top of the same menu: check slower outside them, and keep reviews for the morning.

- The switch, then the times. Enter or leaving the field saves; a wrong time is refused.
- On: two lists, **inside: check every** and **outside: check every**. The pill says the hours too
  (**every 1m · 08–19**).
- Off: **off: the same at any hour** and one **check every** list.
- Outside the hours: notifications wait (a critical error still notifies), reviews wait for the morning. What you
  press runs at any hour.

## The controls row

In order: **Check now**, the two switches, then **Power** alone at the right end. On a narrow window the
row wraps; Power stays last. Each switch has a small **?** after its name: hover it, Tab to it or tap it to read
what the switch does on, what off, and its default (Working hours has one too, in the check menu).

- **Check now**: looks at GitHub right away and says what it found ("api #209: reply from james", "nothing new").
  From the press until that answer the chip says **checking now** and its countdown stops (the panel: **Checking**).
  Pressed while a check runs, it checks again right after that one (**checking now · again right after**).
- **Notifications**: a macOS notification for each new PR event (see below). A critical error still notifies with
  it off.
- **Automatic review**: Claude reviews new PRs and pushes in the background. With a daily limit, the line under it
  counts the passes (**4 / 10 today**); outside the working hours it says **waits until 08:00**. Each repo has its
  own **Auto review** switch in [Repos](../repos/README.md). More:
  [Reviews → On, off, or limited](../../reviews/README.md#automatic-review-on-off-or-limited).
- **Power** (at the right end, an icon alone): red while PR Watch runs. A click asks first, then shuts it down: no
  PR checks, no reviews, no updates, also after a restart. With a review running it asks whether to let it finish or
  stop it. Shut down, it is green: a click powers it on, without asking. The dashboard stays open.

**Quit the app.** Quit (⌘Q, the menus, the panel) stops everything as Shut down does, then quits: the watcher, the
review sessions and the dashboard. A running review is named first (Quit / Cancel). Opening the app again powers the
watcher on, unless you had pressed Shut down before: then it stays off until **Power on**.

## On the right

- **Needs you · 2**: shows only while something waits for your decision on My PRs (a finding gone to you, a push
  only you can clear); a click opens the first such card. See [My PRs](../my-prs/README.md).
- **Update**: shows only when a new release is out. See [Updates](../updates/README.md).
- **The version** (`v1.50.0`): a click shows **What's new** in it.
- **Buy me a coffee**: how to thank the person who builds PR Watch.
- **The theme button**: Auto, Light, Dark and the colour themes. See [Themes](../themes/README.md).
- **⚙ Settings**: everything else. See [Configuration](../../configuration/README.md).

Buy me a coffee and Update keep their words while the header's one row has room for them. With less room, Buy me a
coffee shows its cup alone first (its name in the tooltip), then Update its arrow alone (the tooltip names the new
release).

## Notifications

- A PR opened, pushed or answered, or one of your comments that someone else resolves, is a macOS notification. A
  click opens the PR.
- When something of pr-watch's own breaks, it tells you too, and again when it works. See
  [Errors](../errors/README.md).
- In the desktop app they come in its name. Turned off for PR Watch in System Settings, they are off.
