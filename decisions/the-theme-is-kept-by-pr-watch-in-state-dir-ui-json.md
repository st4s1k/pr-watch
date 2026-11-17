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
Why: the maintainer: "when I restarted my theme was back to dark"; the page's storage belongs to its port, and a
restart often took a new one. A look, not a setting. It never makes a Settings save or Undo.
