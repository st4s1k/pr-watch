---
name: the-update-check-runs-when-the-dashboard-starts
date: 2026-09-26
section: product
state: in force
---

# The update check runs when the dashboard starts and then every 6 hours

(`update_check_interval` 21600). A config
with its own value keeps it; **Check for updates** stays; one notification per new release.
Why: that is how normal apps do it. They look at launch, then on a long timer.
