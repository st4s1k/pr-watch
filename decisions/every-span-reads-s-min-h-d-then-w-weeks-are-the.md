---
name: every-span-reads-s-min-h-d-then-w-weeks-are-the
date: 2026-10-01
section: product
state: in force
---

# Every span reads s, min, h, d, then w: weeks are the largest unit.

"42 s", "25 min", "3 h", "2 d", from 7 days
whole weeks ("18 w"), never months or years; rounded, never "60 min", "24 h" or "7 d". The dashboard's `span()` and
`prwatch.span()` (the setup page, the Health lines, the reference repos) keep the same rule.
Why: the maintainer, on "CI red · 126 d": "more than 24h 1d, 7d - 1w, max in weeks, months are variable, don't want
to mess with calendars".
