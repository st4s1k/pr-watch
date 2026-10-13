Queue item (WORK.md): **Working hours for the whole checker.** The maintainer: "the time interval we set should be for the whole checker, I don't need checks every minute after hours", then chose: outside the hours a slow check, not none.

Today: the hours (auto_review.hours from/to, default 08:00–19:00; the maintainer's 08:00–23:00) apply only to automatic review; the watcher checks every check_interval day and night (DECISIONS: "Automatic review keeps working hours; the Stale-main guard does not").

Build:
1. The hours become the app's "Working hours" (one setting for the whole checker; keep reading auto_review.hours for older configs and move them to the new key on the next save; say which key). Inside them: everything as today. Outside them: the watcher checks PRs every `after_hours_interval` (new key, default 3600 s; presets in Settings: Off, 30m, 1h, 2h, in the same preset style as "Check PRs every"); Off = no PR checks until the hours start (the first check then catches up at once).
2. An after-hours check does what a check does for the Stale-main guard (holds and releases, so a PR opened at night is held), and queues background reviews for the morning as today; it sends no notifications except critical errors (DECISIONS: a critical error always notifies).
3. Updates keep their own schedule, unchanged. Manual and Pause keep their rules (Manual: only Check now; Pause: nothing). Check now always checks.
4. The chip outside the hours: "after hours · next check 01:00" (the countdown to the next slow check); the header's hours control and Settings show "Working hours" with a line on what happens outside ("Outside: a check every hour, no notifications; set it to Off for none").
5. DECISIONS.md: replace "Automatic review keeps working hours; the Stale-main guard does not" with the new rule and its Why (the maintainer's words).
6. It builds on the watcher's tick (the next check counts from the end of the last one, TICK 10 s): the due rule uses the after-hours interval outside the hours.

Tests (injectable clock, fake launchctl): inside the hours checks every check_interval; outside every after_hours_interval; Off: none outside, one at the start of the hours; a guard hold is still posted at night; no notification at night except a critical one; Manual and Pause unchanged; Check now at night checks; an older config with auto_review.hours keeps its hours; the chip says "after hours · next check HH:MM".
Changelog title: "### Working hours for the whole checker".
