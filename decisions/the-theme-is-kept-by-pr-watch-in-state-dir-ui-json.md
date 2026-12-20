---
name: the-theme-is-kept-by-pr-watch-in-state-dir-ui-json
date: 2026-10-02
section: product
state: in force
---

# The theme is kept by pr-watch, in `<state_dir>/ui.json`, not by the browser and not in config.json.

The server
puts it into every page before it paints; the browser's storage is only a copy; `?theme=` shows one without keeping
it. A start takes its last port back (it waits up to 3 s for it).
Why: the maintainer reported the theme resetting to dark on restart. Page storage belonged to its port, which changed on restarts. A look, not a setting. It never makes a Settings save or Undo.
