---
name: your-own-team-presets-live-in-state-dir-presets
date: 2026-09-26
section: product
state: in force
---

# Your own team presets live in `<state_dir>/presets.json`; the built-in file is never written.

Delete on a built-in
preset only hides it on this Mac (Restore built-ins brings it back); to change one, Duplicate it. Why: a release
replaces `presets/default-presets.json`, so an edit there would be lost or block the update. The state folder is
outside the checkout. It survives updates and an uninstall without `--purge`, and already holds the rest of what is
yours (logs, errors, review state).
