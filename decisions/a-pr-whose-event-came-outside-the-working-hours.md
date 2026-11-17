---
name: a-pr-whose-event-came-outside-the-working-hours
date: 2026-09-26
section: product
state: in force
---

# A PR whose event came outside the working hours gets its background pass when the hours start

A PR whose event came outside the working hours gets its background pass when the hours start, one at a time,
smallest first. Its size and the daily limit are checked then, and it is counted then. Why: outside the hours
automatic review is only paused, not off; a PR opened at night still needs its review in the morning.
