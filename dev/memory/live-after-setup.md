---
name: live-after-setup
description: "A tools push saying 'Live after prw-dev run setup <part>' runs by post-merge hook; a commit runs here only once this checkout has it (check program newer than commit); a mod needs /reload-plugins"
metadata:
  type: feedback
---

## Hook runs the parts

Commit msg "Live after prw-dev run setup <parts>" → post-merge hook runs those parts when this checkout pulls/fast-forwards (since 2026-11-07, detached, main checkout only); output `~/.pr-watch-dev/state/live-after.log`.
Why: 2026-11-02 /settle went live 54 min after it shipped; 2026-11-07 the dev tools' move to Rust 24 min.
How: don't run the parts; check live-after.log once this checkout has the commit, and that the built program is newer than the commit (ticket board's program stayed old through 5 Live-after commits until the maintainer asked). Reset, update-ref, a pull that rebases don't fire it → run parts by hand. The push adding the hook (githooks) is run once by hand. Devboard restarts itself on new code.

## Live only when this checkout has the commit

Runners run this checkout's `dev/`. A commit on origin main runs here only after the tools runner moves main to it. Before saying a loop runs a commit: `git merge-base --is-ancestor <sha> main`; same before giving the word for a one-time step (cleanup).
Why: 2026-11-04 cleanup ran old code, deleted runners' id files from before Oct 28; work day learned 18.9 % instead of 11.2 %.
Hand build ends its push by fast-forwarding the main checkout (dev/agents/build.md): after its report check `git status -sb` shows no "behind" (2026-11-05 ticket board 0.38.0). After a push to main from a worktree: `git pull --ff-only` in the main checkout so the post-merge hook builds it (2026-11-22 5 worktree pushes sat unbuilt, runners ran an old program until the maintainer asked if devboard needed a restart).

## Mod needs /reload-plugins

A chat runs a changed/new mod (dev/settle-mod) only after `/reload-plugins` or restart; /clear doesn't load it. After such a push ask the maintainer in 1 line to type it in each open chat. `ps -o lstart= -p <claude pid>` shows if a chat started before the commit. Mod loaded w/ `--plugin-dir` reloads hooks on save. New top-level skills need `/reload-skills`. Why: 2026-11-05 said restart, reload was enough; settle mod sat unloaded all day.
