---
name: your-own-team-presets-live-in-state-dir-presets
date: 2026-09-26
section: product
state: in force
---

# Your own team presets live in `<state_dir>/presets.json`.

To change one, Edit it; Duplicate makes a new one from it; Delete removes it. Why: the state folder is
outside the checkout. It survives updates and an uninstall without `--purge`, and already holds the rest of what is
yours (logs, errors, review state). No preset ships with the app (see "This repo ships no team preset; only presets a
person adds exist.").

Then (2026-12-22). Delete is called Remove.
