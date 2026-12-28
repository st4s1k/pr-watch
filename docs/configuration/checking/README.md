# Settings › General: Checking

How often pr-watch looks at GitHub, when it works for you, and when it tells you. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **General**. **Check PRs every**, **Notifications**, and **Working hours** live in **General** (with **Outside the hours** and extra options under **General › Advanced**). The **Every** popover in the top bar also sets
**Working hours**, **From** and **To**, and the **After hours** interval.

![Settings, Checking](../general/settings-general.png)

### Check PRs every

How often PR Watch looks at GitHub for new PR events, and whose turn it is. Shorter: you hear sooner. **Manual**:
it checks only when you press **Check now** (none at login, at install or on Power on), for when you want it quiet
until you ask. The next check starts this long after the last one ended, so checks never overlap. A new value
applies from the next check.

Key `check_interval`, default `60` (1 min), in seconds; `0` is Manual. Pick a preset from the dropdown (Manual, 1 min
to 1 h). Rule: at least half a minute, or Manual.

### Notifications

A macOS notification for each new PR event, and for an error: the first time, again while it goes on (below),
and once it has worked again for 10 min. A click on a PR's notification opens the dashboard at its card, scrolled to
and lit; click the PR number link at the top of the card to open it on GitHub. A PR no longer open gets one line on its tab, with its GitHub link. Only
the running app posts and handles notifications. An error's opens what it names. Turn
it off if you only want to look at the dashboard. A critical error
(nothing is checked or posted) notifies also when this is off, and in Manual; only Shut down silences it.

Key `notifications.on`, default `true`.

### Working hours

Turn it on when you do not need checks a minute apart at night. Inside the hours: checks with the time between checks above,
notifications and automatic review. Outside: a slower check (below), no notifications but critical ones, and
reviews wait for the morning. Plan by itself and Build by itself wait too. Off: always working. Whatever you press
(Review now, Check now, Approve) runs at any hour. A window across midnight works (22:00 to 06:00); the same time
twice means all day.

Key `working_hours.on`, default `false`. A config with hours saved before this switch keeps them on.

### Working hours from

When your working day starts, local time, 24 h. A PR that came in at night gets its review when the hours start,
smallest first.

Key `working_hours.from`, default `08:00`. Rule: a time of day, 24 h (HH:MM, e.g. 08:00).

### Working hours to

When it ends. A window across midnight works (22:00 to 06:00); the same time twice means all day.

Key `working_hours.to`, default `19:00`. Rule: a time of day, 24 h (HH:MM, e.g. 08:00).

The next two sit in the page's fold.

### Outside the hours

How often it still checks outside the hours, quietly: PRs that came in are queued for the morning, only a critical
error notifies. **Manual**: no check by itself outside the hours, only Check now. The first check of the working
hours comes at once.

While Working hours is off, this row and the From and to fields are greyed and take no click.

Key `after_hours_interval`, default `3600` (1 h), in seconds. Rule: at least 1 min, or Manual.

### Still failing after (min)

How often an error that goes on reminds you, until you acknowledge it in Errors. `0`: only the first time and
when it works again.

Key `errors.still_failing_minutes`, default `30`. Rule: a whole number of minutes, 0 or more.
