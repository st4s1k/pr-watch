---
name: health-has-no-watcher-check
date: 2026-11-06
section: how-we-build
state: in force
---

# Health has no Watcher check.

`prw serve` is the watcher, so the old app's `watcher` line and problem are dropped.
Health lists `config`, `login:<host>`, `repo:<name>`, `state`, `background` (while background reviews are wanted)
and `updates`, each green, amber or red, and `ok` with `problems`. A rule that finds nothing (sessions, errors,
moves) has a line only while it is red. Why: the parity run (2026-11-06) found the page keyed on these ids, and the maintainer confirmed the old app wins every difference.
