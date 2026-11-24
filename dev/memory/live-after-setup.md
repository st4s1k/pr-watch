---
name: live-after-setup
description: "A tools push saying 'Live after prw-dev run setup <part>' runs by the post-merge hook; a commit runs here only once this checkout's main has it; a mod needs /reload-plugins"
metadata:
  type: feedback
---

## The hook runs the parts

A commit message with "Live after prw-dev run setup <parts>" gets those parts run by the post-merge hook when this checkout pulls or fast-forwards (since 2026-11-07, detached, main checkout only). Output goes to ~/.pr-watch-dev/state/live-after.log.

**Why:** 2026-11-02 /settle shipped 12:01, live 12:55. 2026-11-07 da902b426, 14:02 to 14:26.

**How:** do not run the parts. Check live-after.log once this checkout has the commit. A reset, update-ref or a pull that rebases does not fire it, run the parts by hand then. The push that adds the hook (githooks) is run once by hand. The devboard restarts itself on new code.

## A commit is live only when this checkout has it

The runners run this checkout's `dev/`. A commit on origin's main runs here only after the tools runner moves main to it. Before saying a loop runs a commit, check `git merge-base --is-ancestor <sha> main`. Check before giving the word for a one-time step such as a cleanup.

**Why:** 2026-11-04 the 10:33 cleanup ran the old code and deleted the runners' id files from before Oct 28. The work day then learned 18.9 % instead of 11.2 %.

A hand build ends its push by fast-forwarding the main checkout (dev/agents/build.md). After a hand build reports a push, check `git status -sb` shows no "behind" (2026-11-05 ticket board 0.38.0).

## A mod needs /reload-plugins

A chat runs a changed or new mod (dev/settle-mod) only after `/reload-plugins` or a restart. /clear does not load it. After such a push, ask the maintainer in one line to type it in each open chat. `ps -o lstart= -p <claude pid>` shows whether a chat started before the commit. A mod loaded with `--plugin-dir` reloads its hooks on save. New top-level skills need `/reload-skills`.

**Why:** 2026-11-05 I said restart, a reload was enough, and the settle mod sat unloaded all day.
