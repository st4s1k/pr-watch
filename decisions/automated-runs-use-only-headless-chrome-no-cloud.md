---
name: automated-runs-use-only-headless-chrome-no-cloud
date: 2026-10-07
section: how-we-build
state: in force
---

# Automated runs use only headless Chrome; no cloud builds and no workflows unless the maintainer asks.

Every
automated Chrome run (the runners, the tests job, release pictures, mockups) uses $CHROME, Chrome for Testing's
headless shell, never the branded Google Chrome. Every runner's cloud switch stays off; the cloud code stays for
others. Workflows stay off for the runners.
Why: the branded Chrome, started and killed dozens of times an hour, broke its own updater; the maintainer,
2026-10-07: "this popup appears multiple times in a row, there's no question, fix it". The $250 cloud credit was
one-time, all used 2026-10-17; the maintainer, not paying for extra usage, keeps the code ("maybe someone will be
willing to spend cloud credits"). Workflows cost about twice as much and were not faster; the maintainer,
2026-10-07: "ok" to turning them off.
Chrome details (2026-10-07). The wrapper is ~/.cache/chrome-headless-shell/current, installed with `npx
@puppeteer/browsers install chrome-headless-shell@stable --path ~/.cache/chrome-headless-shell`. To update, install
again and point the wrapper's exec line at the new folder. run-queue.sh exports CHROME to it; tests/browser.py and
bin/release.sh honour it. Do not symlink the binary, because it finds icudtl.dat next to its real path. Why: the
branded
Chrome, started and killed dozens of times an hour, cut its own GoogleUpdater install short and left an empty
GoogleUpdater.app. Google's hourly launchd job kept starting it and macOS showed "GoogleUpdater Not Opened" again
and again (the maintainer: "this popup appears multiple times in a row, there's no question, fix it"). If the popup
returns, first check that ~/Library/Application
Support/Google/GoogleUpdater/Current/GoogleUpdater.app/Contents/MacOS is not empty.
Then (2026-10-25): a Sonnet agent wrote its own wk.swift (a visible WKWebView window). It popped over the
maintainer's screen again and again. So every agent brief that drives a page says headless Chrome only, real input
through CDP, never a visible window or app.
Why cloud is off (2026-10-10 to 2026-10-17). Cloud sessions reach the company's GitHub Enterprise host only on
Team/Enterprise plans, and the account is a personal one. A session started from an upload cannot push back (a
depth-1 copy is 29 MB, the full repo 812 MB, the limit 100 MB). Self-hosted environments are Team/Enterprise only
and bill plan usage. Cloud builds ran from 2026-10-15 against the private github.com copy only; the one-time $250
cloud credit was all used on 2026-10-17. The maintainer is not paying for extra usage, but keeps the cloud code
("maybe someone will be willing to spend cloud credits, we would have controls for that in devboard"). Do not
propose cloud
builds again unless the plan or the git host changes.

Then (2026-11-17): the git host changed, and pr-watch's own repo lives on the github.com copy. Cloud builds stay off
until the maintainer asks.

Then (2026-11-26): the maintainer asked. One lane, Tests, builds as a Claude Code cloud session for a trial, after the reset on Monday 2026-11-30. The cloud computer is free, but its tokens count toward the same week, so the gain is the Mac's RAM, CPU and disk, not usage. Plan, review, check and push stay on the Mac, and company repos never go to the cloud. Only the dev runners' sessions on pr-watch's own repo may run there. PR Watch's own sessions (reviews, fixes, tickets, chats) and anything under ~/.pr-watch never do, since they hold company data (the maintainer, 2026-11-26: "remote session only for pr watch dev sessions, pr watch has company data"). After 5 items, the log compares the lane with its last 5 local items. Item: tools/item-one-queue-lane-can-run. The maintainer, 2026-11-26: "yes".
Then (2026-12-01): Refactor builds in the cloud too, beside Tests. Why: the Tests lane had no item after its switch, so
the trial had nothing to measure. Refactor has a few plain code moves, where a bad cloud build costs little. The
maintainer said yes when the dev chat proposed it.

Then (2026-12-04 23:26): every lane builds on the Mac again, and no new cloud session starts. A cloud session already running ends by itself. Why: the Claude week may run out before a cloud session ends its work, and that would be bad. The maintainer asked for it.

Then (2026-12-08 17:35): the maintainer moved five lanes to cloud builds with the switch on the devboard. They are App features, App bugs, Tests, Tools and Refactor. This replaces the Then of 2026-12-04 23:26 for these lanes. The cloud session writes the code. The item then waits for a cargo slot on the Mac for its checks and its push. The settings lines in queue.log hold the switch, and no words came with it. The dev chat wrote this line the same day (topic dev-speed).
