---
name: my-tickets-shows-the-last-list-at-once-with-its
date: 2026-10-30
section: how-we-build
state: in force
---

# My tickets shows the last list at once, with its time, and updates it in place after the check (2026-10-30).

Stale-while-revalidate (RFC 5861): prw keeps the last read with its time. The page shows it at once with "as of HH:MM"
and "checking now" while a check runs. It shows "Reading your tickets…" only when no read was ever kept. A failed
check keeps the last list and says so. Built in the Rust lane after Tickets in prw (item tickets-last-read-at-once),
not in the Python app the switch deletes. Why: the maintainer kept seeing the loading screen when opening Tickets. They wanted a cached view updated after check and chose building it in Rust.
