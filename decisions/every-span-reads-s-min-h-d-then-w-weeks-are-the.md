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
Why: seeing a 126-day CI red badge, the maintainer asked to show 1d past 24h and 1w from 7d. Weeks stay the cap to avoid variable calendar months.
