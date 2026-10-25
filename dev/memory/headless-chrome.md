---
name: headless-chrome
description: "All headless page/test/mockup runs use Chrome for Testing's headless shell (~/.cache/chrome-headless-shell/current), never the branded Google Chrome"
metadata:
  node_type: memory
  type: project
  originSessionId: 30343a3a-2c4b-4550-84b9-e337dc8868d2
  modified: 2026-10-25T00:48:27.101Z
---

Since 2026-10-07, every automated Chrome run (the runners, the tests job, release pictures, pictures/mock.py,
shoot.py) uses `~/.cache/chrome-headless-shell/current`, a wrapper around Chrome for Testing's headless shell
(installed with `npx @puppeteer/browsers install chrome-headless-shell@stable --path ~/.cache/chrome-headless-shell`;
to update, install again and point the wrapper's exec line at the new folder). run-queue.sh exports CHROME to it;
tests/browser.py and bin/release.sh honour CHROME. Do not symlink the binary: it finds icudtl.dat next to its real path.

**Why:** the branded Chrome, started and killed dozens of times an hour, cut its own GoogleUpdater install short and
left an empty GoogleUpdater.app in ~/Library/Application Support/Google/GoogleUpdater; Google's hourly launchd job
(com.google.GoogleUpdater.wake, exit 78) kept starting it and macOS showed "GoogleUpdater Not Opened" again and again
(the maintainer: "this popup appears multiple times in a row, there's no question, fix it"). Repaired 18:05: the
broken 152 copy moved to ~/.claude/backups/googleupdater-152-broken-2026-10-07, the bundled updater's --install run
by hand; Current -> 156, the wake job exits 0.

**How to apply:** any new script that starts Chrome headless uses $CHROME or the wrapper, never
/Applications/Google Chrome.app. If the popup returns, check `ls ~/Library/Application Support/Google/GoogleUpdater/Current/GoogleUpdater.app/Contents/MacOS`
(empty = broken copy) before anything else.

2026-10-25: a Sonnet bug agent wrote its own wk.swift (a visible WKWebView "Test PR Watch" window) to test
keyboard input; it popped over the maintainer's screen again and again. Every agent brief that drives a page says:
headless Chrome only, real input through CDP, never a visible window or app.

Recorded in DECISIONS.md (2026-10-22).
