# Ages read in weeks past 7 days

The maintainer, on a card that said "Author must fix: CI red · 126 d" (2026-10-01): "we should format this as well as
we did with time, more than 24h 1d, 7d - 1w, max in weeks, months are variable, don't want to mess with calendars".

Rule, for every span shown (a card's age, "5 min ago" in Recent and Activity, the Health lines, the setup page):
under 1 min "42 s", under 1 h "25 min", under 24 h "3 h", under 7 d "2 d", from 7 d on whole weeks "1 w", "18 w".
Weeks are the largest unit: never months or years (months differ in length).

Build:
- `span()` in dashboard/index.html and `span()` in bin/setup.py follow the same rule (today the page rounds and
  setup.py floors: pick one, the page's rounding, for both). Look for other spans that print days (grep for
  `86400`, `" d"`) and make them use these two.
- countdown() (time left, under 1 day) and the time-of-day rule (`when()`, `prwatch.when()`) stay as they are.
- DECISIONS.md, next to the time rule: "Every span reads s, min, h, d, then w: weeks are the largest unit." with
  the maintainer's words.
- Tests: the page's span at 59 s, 59 min, 23 h, 6 d, 7 d, 126 d (18 w), 400 d (57 w); setup.py's the same; a card
  with a 126-day age shows "18 w".
