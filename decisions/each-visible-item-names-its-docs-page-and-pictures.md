---
name: each-visible-item-names-its-docs-page-and-pictures
date: 2026-10-13
section: how-we-build
state: in force
---

# Each visible item names its docs page and pictures; a docs sweep in each release catches drift.

A queued item
that adds something visible says in Expected where it goes in the docs (docs/using/…, README) and which pictures change. The
same holds for the dev board (its README, preview.txt) and plugins. Once a day a short docs sweep queues one S ·
docs item
per drifted page; it changes nothing itself.
Why: builders fix only their own item's docs, so pages, pictures and skill gists drift between items. The
maintainer, 2026-10-13: "and in docs, don't forget a docs sweep periodically to keep everything up to date, images
docs etc".
Then (2026-11-07, 03:10). The watchdog starts the docs sweep in a tmux session of its own. It has its own model,
effort and source ("Background Claude jobs are jobs, not runners").
Then (2026-11-15 15:03). The docs sweep is a step of the release cut, after the suite is green and before the tag. It
reads the pages the release touched, and every page once 7 days passed. Drift queues one docs item, and the release
waits for it, at most 3 h. A sweep that fails or may not start lets the release go. Run now stays.
Was: the heading said "a daily docs sweep", and the watchdog started it at a cron time. Why: the maintainer, 01:08,
"same docs sweep", "before release, after tests are green". Topic cron-settings, "your picks" at 15:03.
