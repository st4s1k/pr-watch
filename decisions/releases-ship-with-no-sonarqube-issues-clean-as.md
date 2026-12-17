---
name: releases-ship-with-no-sonarqube-issues-clean-as
date: 2026-12-17
section: how-we-build
state: in force
---

# A build runs no Sonar check; the scan after a release is the net (2026-12-17).

First one item fixes every open issue, so main is at zero. Then each build (feature, bug and tools runners) scans its
own changes before handover and fixes the issues it added, in the same session. If Docker or the server is down or the
check takes over 3 minutes, the build goes on and says "skipped", never parks. The after-release scan below stays as
the safety net. Why: the maintainer, "could we fix them all before releasing on each pre-release?"; "Clean as you code".

Then (2026-12-17, topic what-keeps-bad-code-out): a build runs no Sonar check any more. Only the scan after a release stays
(see "Each release is scanned by SonarQube after it ships"). Why: the check skips Rust, which is nearly all the code, its
Rust rules are Clippy's own, and each build waited for it. The maintainer agreed on 2026-12-17 ([sonar-1]). The downside:
the ticket board's TypeScript is scanned only after a release.

Was: Releases ship with no SonarQube issues: clean as you code; the after-release scan is the net (2026-10-24).
