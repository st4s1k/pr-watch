---
name: the-header-holds-the-status-and-its-buttons-the
date: 2026-10-03
section: product
state: in force
---

# The header holds the status and its buttons; the control bar holds Check now, the picker and Power; Automatic review is on the Repos heading.

The page has four areas. They are Header (the title, the status, the header's
buttons). Control bar (Check now | the picker … | Power at the far right, thin lines between). Main column (the tab
bar over the PR bands). Side column (the links, Review queue, Repos, Recent). Notifications is a round bell between
the theme button and `⚙` (a slash when off). Automatic review is "Auto review" on the Repos heading, in the column and
size of each repo's own. Off, each repo's switch is greyed and disabled, keeping its position (Settings › Repos &
rules too). Shut down says the same everywhere what it stops. It shows in the status "Shut down since 00:54 · no
checks · no reviews · no updates" (and a review finishing, the queue), and in the question in rows Stops, Keeps,
Queued, Running. No strip. The picker's menu is one component for the dashboard and the panel. Its times are 24 h text
a click picks the hour or the minutes of, `↑` `↓` step. It is not a native time field, which shows AM / PM on a Mac
set to a 12 h clock. The menu-bar panel keeps its own switch rows. The page grows about 6 KB (the bell, the shut-down
words, the time stepping): tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-03): "move notifications to the button in the header, and move auto review to the
repos title aligned with other autoreview buttons", "individual repo auto review toggles disable and gray out when
global auto review off", "move the poweroff button to the right", "move the status without the picker back into
the header", "on mobile Title > buttons > status > control bar"; on Shut down: "too much prose, be more technical".
