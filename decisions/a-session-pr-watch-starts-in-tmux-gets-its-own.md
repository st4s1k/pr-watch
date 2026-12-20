---
name: a-session-pr-watch-starts-in-tmux-gets-its-own
date: 2026-10-13
section: how-we-build
state: in force
---

# A session PR Watch starts in tmux gets its own Docker config, `<state_dir>/docker`, never Docker Desktop's helper

It is yours without `credsStore` and `currentContext`, `DOCKER_HOST` from your current context (unless you set it),
your `cli-plugins` still found. With saved logins (an `auths` entry or a `credHelpers`) it uses `osxkeychain`, which
reads the same keychain items without Docker Desktop's app data. No `~/.docker`: nothing changes. `~/.docker` is never
changed. Jib reads `~/.docker/config.json` whatever `DOCKER_CONFIG` says, so sessions also get a stand-in helper on
PATH (`<state_dir>/docker-bin`) that forwards to `osxkeychain`. What a session spawns or opens gets your Docker config
back (`PR_WATCH_DOCKER_FROM` names it; `sessionenv.outside()` and the stand-in `open` undo the swap). So Docker
Desktop and a tmux server it starts never keep a state folder. Code: `bin/core/dockerenv.py`.
Why: on 2026-10-13, the maintainer objected to repeated keychain prompts for app users since Allow does not stick for tmux. On 2026-10-22, they approved swapping in the stand-in helper after prompts returned from Jib. On 2026-10-26, they asked why `tickets/.pr-watch` remained after Docker Desktop kept the old folder as its Docker config. The Errors panel names an old folder still in use, then the line that removes it (`bin/oldstate/`).
