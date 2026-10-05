# The App Management pop-up again: nothing may write into the app

2026-10-01 ~10:49 local: macOS showed "Privacy & Security: 'PR Watch' was prevented from modifying apps on your Mac"
again (first seen 2026-09-29; "No writes into the app" shipped then). No update ran then (last at 07:04). Running at
that time: the dashboard server (child of the app), the watcher, a My PRs private review session
(tmux pr-watch-billing-61, started 10:36, open for questions). /Applications/PR Watch.app has no __pycache__ (the
write was blocked). Suspects: a script or module imported before `sys.dont_write_bytecode` is set (prwatch.py sets
it while being imported, so its own .pyc may be written first), bin/qr.py (no setting), the private review
session's environment (PYTHONDONTWRITEBYTECODE may be missing for My PRs sessions), anything new since v1.11 that
writes next to its own file (logs, caches, temp files) instead of the state folder.

Fix:
- Find the writer: run every entry point (each bin script's commands, the dashboard server's endpoints, the watcher's
  cycle, a background pass's and a private review's commands, the support bundle, the update check) from an app
  copy whose Contents/ is made read-only (chmod -R a-w) in a sandbox, and record every failed write (PermissionError,
  or a file appearing). The test fails on any write into the app copy.
- Make each entry point set PYTHONDONTWRITEBYTECODE=1 for itself and its children before importing anything of
  pr-watch (the app's launcher and the LaunchAgent plist carry the env; every bin script's first lines set
  sys.dont_write_bytecode before its imports); tmux sessions (review and private review) get the env.
- Tests: the read-only-app test above covers all entry points (including My PRs); one line in the changelog.
