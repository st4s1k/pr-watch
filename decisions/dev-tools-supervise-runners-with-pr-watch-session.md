---
name: dev-tools-supervise-runners-with-pr-watch-session
date: 2026-12-15
section: how-we-build
state: in force
---

# Dev tools supervise runners with pr-watch-session instead of tmux.

The dev tools run the watchdog, loops, jobs, and Linux tests under `pr-watch-session` in `~/.pr-watch-dev/host/`, with no external tool.

`prw-dev run attach <name>` and `prw-dev run screen <name>` give shell access over the host socket, beside viewing inside `PR Watch (Dev)`.

On macOS, `pr-watch-session` starts outside the GUI app's coalition so app updates leave no ghost Dock icon.

On first start, `prw-dev` drains and stops leftover `pr-watch-*` tmux sessions cleanly, while `PRW_DEV_MUX=tmux` stays as a short-term fallback.

Why: On 2026-12-15, the maintainer revisited replacing `tmux` in dev tools and picked Option C to drop the last `tmux` need.

Then (2026-12-22): the tmux fallback `PRW_DEV_MUX` and the one-time stop of old tmux sessions are gone. A missing `pr-watch-session` is an error that names `prw-dev run setup board`. Why: the cutover ended on 2026-12-16, and the silent fallback made a broken install look like nothing runs.
