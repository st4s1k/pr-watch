---
name: the-first-run-is-parts-under-setup-screen-1-stays
date: 2026-10-31
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The first run is parts under /setup; screen 1 stays screen 1 until Continue (2026-10-31).

Every screen is the
path `/setup` or a part htmx swaps in under `/setup/…` (local only, never the phone). Screen 1 polls itself while
something blocks and keeps showing, with Continue on, once the last blocker is fixed. Start watching on a run again
keeps every other key of config.json. It only sets the host, the login, the ticked repos and Automatic review. A first
run writes config.json.bak as a copy of the first version. Why: the item rust-install, part 3.

Retired (2026-12-22): `/setup` and its parts. The Welcome pane that took its place stands in "The first run is one screen, two when something blocks".
