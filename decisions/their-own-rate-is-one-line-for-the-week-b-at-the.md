---
name: their-own-rate-is-one-line-for-the-week-b-at-the
date: 2026-11-10
section: how-we-build
state: retired
---

# (Retired 2026-11-30) Their own rate is one line for the week, b % at the week's start and then a % a day (2026-11-10).

Settings ›
Usage gives Rate mode two numbers, "Start at" (b) and the rate (a, % a day). The builds' line is b + a × days since
the week started, up to 100. It no longer restarts each day at the builds' use, so room left unused carries to the
next day.

Why: the maintainer, 2026-11-10 10:59: "I'd like to configure the f = a*x + b for the build line, so how many
percentages it starts with allowed, and what is the rate of change after that". At 11:04 they put it in Rate mode,
with b for the start of the week and a in % a day. Topic: `dev/topics/build-line.md`.
