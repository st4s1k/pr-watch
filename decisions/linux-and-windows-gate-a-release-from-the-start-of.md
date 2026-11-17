---
name: linux-and-windows-gate-a-release-from-the-start-of
date: 2026-11-02
section: how-we-build
state: in force
---

# Linux and Windows gate a release from the start of the Windows work (2026-11-02).

The maintainer's yes of
2026-11-01 00:10 (linux-test-command: "Linux and Windows run once per release cut ... a release whose Linux or
Windows run fails is not cut") starts with the Windows work, after the Rust done right. Until then Linux and Windows
run once a day on main's head and never block a release. That is as "PR Watch's backend is rebuilt in Rust" (1) says.
Part 2 of linux-test-command stays parked until the Windows work is queued, and goes with it. Why: on the last run
(2026-11-01 19:38) Linux and macOS were red and Windows did not answer. So a gate now would stop every release, the
live bugs' fixes too. The maintainer, quiz 2026-11-02: "Record it, start with the Windows work".
Then (2026-11-15 15:03). Until the Windows work, the check runs after each release that changed `crates/`, not at a
time of day. It still blocks nothing. Was: "once a day on main's head". Why: topic cron-settings, question 3, "your
picks" at 15:03.
