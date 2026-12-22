---
name: linux-and-windows-gate-a-release-from-the-start-of
date: 2026-11-02
section: how-we-build
state: in force
---

# Linux and Windows gate a release from the start of the Windows work (2026-11-02).

On 2026-11-01 (linux-test-command), the maintainer approved running Linux and Windows per release cut and blocking failed cuts. That starts with the Windows work, after the Rust done right. Until then Linux and Windows
run once a day on main's head and never block a release. That is as "PR Watch's backend is rebuilt in Rust" (1) says.
Part 2 of linux-test-command stays parked until the Windows work is queued, and goes with it. Why: on the last run
(2026-11-01 19:38) Linux and macOS were red and Windows did not answer. So a gate now would stop every release, the
live bugs' fixes too. On 2026-11-02, the maintainer picked recording it and starting with the Windows work.
Then (2026-11-15 15:03). Until the Windows work, the check runs after each release that changed `crates/`, not at a
time of day. It still blocks nothing. Was: "once a day on main's head". Why: topic cron-settings, question 3, picked at 15:03.
Then (2026-12-22). Until the Windows work, the check is the nightly run on main (03:00 UTC), read by the tests job. It
still blocks nothing. Was: "after each release that changed `crates/`, not at a time of day". Why: the nightly run did
not exist on this host then. It runs anyway, and the check after each release ran the same tests a second time on four
GitHub machines, 45 to 56 minutes each. The Windows and Linux check left the Jobs table with it.
