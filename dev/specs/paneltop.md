# The panel's top line fits in one line

The maintainer (2026-10-02) sent the menu-bar panel's top line: the power button, then "data from 07:01" wrapped over
three lines, the interval button cut ("every 1m · 08:00–2…"), Check now. Causes: the working hours 08:00–23:59 are
not whole hours, so the pill says the full "08:00–23:59" (hoursShort), too long for 300 px; the status text may wrap;
and as the panel opens it shows its last data ("data from 07:01") until the read it starts at once comes back.

Build (target: line 1 of `specs/panel-accepted.png`):
- Line 1 never wraps and never cuts a control: the status text is one line, cut with … when long (all of it in its
  hover); the power button, the interval button and Check now keep their full size.
- In the panel, the interval button says only the interval ("every 1m"; after hours the moon and the after-hours
  interval, as today); the hours stay in its menu. The dashboard's chip keeps "every 1m · 08–19".
- Opening the panel: until the read it starts at once comes back (or 3 s pass), line 1 shows "Updating…" with the
  spinner, never an old "data from …"; after 3 s without an answer the stale note shows as today.
- Tests (pages, the panel at 300 px): with hours 08:00–23:59, a long status ("Paused since yesterday 14:41 · until
  tomorrow 08:00") and Manual, line 1 is one line high, nothing is cut, the interval button reads "every 1m"; opening
  the panel with old data shows "Updating…", then the fresh state.
