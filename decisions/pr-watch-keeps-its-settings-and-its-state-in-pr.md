---
name: pr-watch-keeps-its-settings-and-its-state-in-pr
date: 2026-10-22
section: product
state: in force
---

# PR Watch keeps its settings and its state in ~/.pr-watch, one folder, named by one resolver (bin/core/home.py); PR_WATCH_CONFIG only overrides it.

An update moves an existing install there once, by a rename on the same disk. Two
folders are never merged (the move is part 2). Until then an install not yet moved runs on its old places (named only
in bin/core/movehome.py). `state_dir` is no setting. A key of that name in config.json is ignored and dropped at its
next save. The "your settings" of the Uninstall entry are ~/.pr-watch. Tickets stay where `tickets_dir` says. Why: no
space in the path, as build tools of unknown repos run in its checkouts (dev/memory/tech-agnostic.md). It is also the
Unix habit for CLI tools. The tickets folder keeps only tickets. The maintainer, 2026-10-22: "why not HOME", then "yes
queue it, move config too", then "make sure the app knows where to access this folder", then "always ~/.pr-watch, env
var is fine". So there is no state-folder setting. PR_WATCH_CONFIG is the one override, for a second copy on one Mac.
