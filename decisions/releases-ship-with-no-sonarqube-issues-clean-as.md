---
name: releases-ship-with-no-sonarqube-issues-clean-as
date: 2026-10-24
section: how-we-build
state: in force
---

# Releases ship with no SonarQube issues: clean as you code; the after-release scan is the net (2026-10-24).

First one item fixes every open issue, so main is at zero. Then each build (feature, bug and tools runners) scans its
own changes before handover and fixes the issues it added, in the same session. If Docker or the server is down or the
check takes over 3 minutes, the build goes on and says "skipped", never parks. The after-release scan below stays as
the safety net. Why: the maintainer, "could we fix them all before releasing on each pre-release?"; "Clean as you code".
