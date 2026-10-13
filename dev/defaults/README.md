# Default runner state

What `dev/setup.sh` puts in `dev/state/` on a Mac that has none of it yet; a file already there stays as it is.

- `gate.json`: the usage gate on, 0 points above the pace line (the dev board's Gate box changes it).
- `sessions.json`: each runner's sessions on Claude Code's own model and effort, workflows off (the dev board's
  session settings change it).
- `.test-later`: builders write tests and run none; the tests job runs the full suite on each release (the
  maintainer, 2026-10-06).
