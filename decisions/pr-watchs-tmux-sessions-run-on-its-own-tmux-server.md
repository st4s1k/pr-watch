---
name: pr-watchs-tmux-sessions-run-on-its-own-tmux-server
date: 2026-10-01
section: product
state: retired
---

# (Retired 2026-12-22) pr-watch's tmux sessions run on its own tmux server (`tmux -L pr-watch`), started from your home folder.

Never the
default server you use; sessions an older version left there are still found and closed. Why: macOS counts everything
on a tmux server pr-watch started as PR Watch's. The maintainer's own sessions on that server built apps, and macOS
said "PR Watch was prevented from modifying apps" (2026-10-01).

Retired (2026-12-22): PR Watch's sessions left tmux for a host process of their own; tmux is called only to end the old app's server. The rule now is "Sessions run in `prw host` and open in your own terminal with `prw attach`".
