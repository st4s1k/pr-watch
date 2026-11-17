---
name: the-working-hours-are-the-whole-checkers-and
date: 2026-09-29
section: product
state: in force
---

# The working hours are the whole checker's, and optional: off (a new install's default) means always working.

A switch (`working_hours.on`) next to the hours, in Settings and in the setup. A config with hours saved before the
switch keeps them on. Off keeps the times for when they go on again. On: default 08:00 to 19:00 local time; the same
time twice means all day. Inside: checks every interval, notifications, automatic review. Outside: a slow check
(`after_hours_interval`, default 1 h; the check interval's values, 1 min too; in Manual, only Check now until the
hours start). It queues reviews for the morning, with no notifications but critical ones. The switch and the times
live in the chip's check menu ("every 1m ▾"), not the controls row. On, it has an "inside" and an "outside" list and
the pill says "every 1m · 08–19". Outside the hours the pill says "after hours · every 1h" with a moon, and Automatic
review's line says "waits until 08:00". Manual, Check now and updates keep their own rules. Why: the maintainer: "the
time interval we set should be for the whole checker, I don't need checks every minute after hours", and chose a slow
check over none. Then: "working hours is quite limiting, I want it to be optional, if off then always working", and
"setting a hard limit of 5 min is arbitrary ... maybe we can reuse the same interval picker that serves two purposes".
The menu: "all those toggles in one row is a bit confusing and when I toggle off working hours it just says "always"",
"not immediately clear which toggle is which"; of three looks the maintainer picked the check menu.
