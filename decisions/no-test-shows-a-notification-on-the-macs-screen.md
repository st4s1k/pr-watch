---
name: no-test-shows-a-notification-on-the-macs-screen
date: 2026-10-04
section: how-we-build
state: in force
---

# No test shows a notification on the Mac's screen.

Each test job writes its notifications to a log of its own
(tests/parallel.py; tests/sandbox.py for a module run alone). `tests/noscreen`, first on the job's PATH, refuses
osascript and terminal-notifier and fails the job, naming what it would have shown.
Why: the maintainer (2026-10-04): "why do I see these notifications with no jobs/workers running, no PRs being
reviewed", "why does clicking on the notification opens an empty script editor". A test's error went to the real
osascript at the start of every suite run.
