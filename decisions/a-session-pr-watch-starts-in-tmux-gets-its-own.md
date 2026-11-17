---
name: a-session-pr-watch-starts-in-tmux-gets-its-own
date: 2026-10-13
section: how-we-build
state: in force
---

# A session PR Watch starts in tmux gets its own Docker config, `<state_dir>/docker`, never Docker Desktop's helper

.
It is yours without `credsStore` and `currentContext`, `DOCKER_HOST` from your current context (unless you set it),
your `cli-plugins` still found. With saved logins (an `auths` entry or a `credHelpers`) it uses `osxkeychain`, which
reads the same keychain items without Docker Desktop's app data. No `~/.docker`: nothing changes. `~/.docker` is never
changed. Jib reads `~/.docker/config.json` whatever `DOCKER_CONFIG` says, so sessions also get a stand-in helper on
PATH (`<state_dir>/docker-bin`) that forwards to `osxkeychain`. What a session spawns or opens gets your Docker config
back (`PR_WATCH_DOCKER_FROM` names it; `sessionenv.outside()` and the stand-in `open` undo the swap). So Docker
Desktop and a tmux server it starts never keep a state folder. Code: `bin/core/dockerenv.py`.
Why: the maintainer, 2026-10-13: "I don't want to see that", "I am thinking big picture for app users", and "I'm
fucking tired of pressing allow every few seconds" (Allow does not stick for tmux). 2026-10-22: "yes, swap it" (the
stand-in helper), after the popups came back from Jib. 2026-10-26: "why do we still have tickets/.pr-watch?" (Docker
Desktop, opened from a session, kept the old folder as its Docker config). The Errors panel names an old folder still
in use, then the line that removes it (`bin/oldstate/`).
