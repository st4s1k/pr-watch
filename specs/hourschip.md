# The working hours move into the check menu

The maintainer (2026-10-01), on the controls row: "working hours toggle needs improvement, all those toggles in one row
is a bit confusing and when I toggle off working hours it just says "always" like it's supposed to mean anything",
then "it is not immediately clear which toggle is which ... is it toggle then text, or text and then toggle" (the row:
Notifications switch, Automatic review switch, a nameless hours switch, 08:00 – 23:00, "paused until tomorrow 08:00").
Shown `specs/hours-accepted.png` (A named switch, B one button, C into the check menu); picked: "C".

**Build to column C of `specs/hours-accepted.png`** (the HTML beside it has the CSS used). No new mockup.

- **The controls row loses the hours:** no third switch, no times, no state word. It keeps Notifications and
  Automatic review, with a separator line between them (each switch with its own name, so one never reads as the
  other's).
- **The chip's interval menu ("every 1m ▾") holds them**, at its top: a "Working hours" heading, the switch and the
  from / to fields (as today: Enter or leaving the field saves, a wrong time is refused and goes back). Under it,
  with the hours on: "inside: check every" and "outside: check every", each the interval list; with the hours off:
  "off: the same at any hour" next to the switch and one "check every" list. The intervals as compact rows (as
  drawn), the one in force highlighted.
- **The pill says both** with the hours on: "every 1m · 08–19" (whole hours shortened, "08:30–19:00" otherwise; all
  day: no times); outside the hours, as today, the moon and the after-hours interval. Off: "every 1m".
- **What "paused until tomorrow 08:00" said** now says itself where it belongs: the pill's moon (outside the hours) and
  Automatic review's count line ("3 of 20 today · waits until 08:00" outside the hours). The word "paused" is only
  Pause's.
- Settings → Checking: the `working_hours.on` help says "The check menu on the status chip does the same", not "The
  switch next to Automatic review".
- The menu-bar panel is the same page: its chip and menu follow; its row loses the hours too.
- The tour: the hours' stop moves to the chip's menu (lit there); the controls stop no longer names them.
- DECISIONS.md, same commit: in "The working hours are the whole checker's", the switch and the times live in the
  chip's check menu, not the controls row; why: the maintainer's words above.
