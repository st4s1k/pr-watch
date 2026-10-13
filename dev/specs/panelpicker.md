# The menu-bar panel uses the same interval picker as the dashboard

The maintainer: "you didn't add the same style picker for the check interval in menu bar view". The panel (/panel)
still shows the old row of presets (a hand and 1m 5m 15m 1h pills) beside Check now / Pause; the dashboard's chip
has the "every 1m ▾" button with its plain menu since v1.25.1, and the after-hours value with a moon since the
working-hours item.

- The panel's chip gets the same button at its end ("every 1m ▾"; "manual ▾"; outside the hours "after hours ·
  every 1h ▾" with the moon), the same plain menu (manual, 1 min, 5 min, 15 min, 30 min, 1 hour; two sections
  hours / after hours when working hours are on), and the same request; the pill row goes. Reuse the dashboard's
  code (the panel is the same page at /panel), not a copy.
- The menu fits inside the 380 px popover (opens to the left/down, never cut).
- If the Stale-main guard removal has not shipped yet when this is built, leave the panel's guard band to it.
- docs/menubar-panel.png is retaken by the next release as usual.
- Tests: the panel has no preset pill row; its chip button opens the menu; picking 15 min sets 900 and the button
  says "every 15m"; the menu stays inside 380 px; outside the hours the moon and "after hours".
