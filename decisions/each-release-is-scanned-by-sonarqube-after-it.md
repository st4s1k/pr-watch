---
name: each-release-is-scanned-by-sonarqube-after-it
date: 2026-10-24
section: how-we-build
state: in force
---

# Each release is scanned by SonarQube after it ships; new reliability and security issues become bug items (2026-10-24).

The tests job scans origin/main (dev/sonar-rescan.sh) after its suite, one scan at a time, only the newest release
when they come faster. It never holds a release. A new reliability or security issue is queued once as a bug item
(rule, file:line, message). The first scan is the baseline and old issues are never queued. Maintainability is only a
number on the Tests job card. Docker or the server down is skipped, with one log line shown on the card, never a
failure. Why: the maintainer asked to run SonarQube before every release, scanning each release and queuing findings.
