# Working hours are optional: off means always working

The maintainer: "working hours is quite limiting, I want it to be optional, if off then always working".
Today (DECISIONS "The working hours are the whole checker's"): default 08:00–19:00, the same time twice means all day;
outside the hours a slow check, no notifications, automatic review waits for the morning.

- A switch **Working hours**, default **off** for a new install: off = always working (every check at the interval,
  notifications, automatic review at any hour; no slow after-hours check, no "queued for the morning"). On = today's
  behaviour with the two times.
- An existing config with `working_hours` set keeps it on with its times (nobody's behaviour changes by the update);
  the times are kept while off, so switching it on again brings them back. "Same time twice = all day" stays accepted
  in config for old files, but the UI no longer needs it.
- The header: the hours next to Automatic review get a small switch; off shows "always" in place of the two time
  fields (compact, no wrap on a phone); on shows the fields as today. The chip, the Your turn "waits for the morning"
  lines and the menu-bar panel follow it.
- Settings: the switch above the two fields and the after-hours interval (both greyed while off), with its why in
  plain words ("On: checks slow down and reviews wait outside these hours. Off: always working.").
- Setup page: the same switch, off by default.
- Tests (injectable clock): off at 03:00 → checks every interval, notifications sent, a pass starts; on → today's
  rules; an old config with working_hours → on; switching off keeps the times; the header shows "always" when off.
- DECISIONS: amend "The working hours are the whole checker's" with "optional, off by default for a new install" and
  the maintainer's words.

## Also: the after-hours interval is the same picker, with the same values
The maintainer: "after hours can still run given the configured time interval, first of all, setting a hard limit of
5 min is arbitrary, I don't why the user can't set it to 1 min, and what would 0 min mean, and is the user informed
somehow that the afterhours timer is active in the UI, maybe we can reuse the same interval picker that serves two
purposes, one value is displayed during the working hours, and another value is displayed after hours with an
indicator or text, or color change, or any combination of those".
- `after_hours_interval` takes the same values as the check interval: manual (0: no check by itself after hours,
  only Check now; this replaces "Off"), 1m, 5m, 15m, 30m, 1h, or any number of minutes ≥ 1. No 5-min minimum (drop
  it from RULES in bin/setup.py). An old config's value stays.
- The chip's interval pill (the in-chip picker item) serves both: inside the hours it reads "every 1m ▾" as today;
  outside them "after hours · every 1h ▾" (or "after hours · manual ▾") with a small moon icon and the pill in the
  after-hours colour (a muted night tint per theme), and the countdown counts to the after-hours check. The chip's
  hover says both ("Working hours 08:00–23:00: every 1 min · after hours: every 1 hour").
- Its menu has two short columns or sections, "hours" and "after hours", each with the same plain items (manual,
  1 min … 1 hour); the one in force now is shown first. Picking in a section sets that value.
- With Working hours off, only the plain picker (one value, no after-hours section, no moon).
- Settings: the after-hours field uses the same picker (Settings → Checking), greyed while Working hours are off.
- Tests: 1 min accepted after hours; manual after hours = no automatic check outside the hours, Check now works;
  the pill text and the moon outside the hours (injectable clock); picking in the after-hours section writes
  after_hours_interval; hours off → one picker; old config values kept.
