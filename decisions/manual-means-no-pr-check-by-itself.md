---
name: manual-means-no-pr-check-by-itself
date: 2026-11-08
section: product
state: in force
---

# Manual means no PR check by itself.

With Manual (`check_interval: 0`) only Check now checks PRs, none at login, at
install or on Power on. What it finds is handled as usual (notifications, automatic review). Updates still run on
their own schedule. Why: Manual is for people who want the watcher quiet until they ask. A check at login or on Power
on would send notifications nobody asked for. Then (2026-11-08): the flow watch raises nothing while Manual is on (the
maintainer, 2026-11-08 14:35, topic fixing-again-146). It counts no lateness for a PR state then; after Manual ends
the whole time in the state counts.
