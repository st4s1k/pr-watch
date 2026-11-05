---
name: live-after-setup
description: "a tools push whose message says 'Live after dev/setup.sh <part>': run that part right after the push; a commit runs here only once this checkout's main has it"
metadata:
  node_type: memory
  type: feedback
---

A tools push whose message says "Live after dev/setup.sh <part>" gets that part run right after it, by me.
**Why:** 2026-11-02 /settle shipped at 12:01 and was live only at 12:55, when I ran `dev/setup.sh hooks` and linked its
skill into .claude/skills.
**How to apply:** the devboard restarts itself on new code now (2026-11-03), so no restart by hand. See [[devboard-name]].

## A commit is live only when this checkout has it

The runners and their loops run the `dev/` folder of this checkout. A commit on origin's main runs here only after the
tools runner moves this checkout's main to it. Before you say a loop runs a commit, check it here with
`git merge-base --is-ancestor <sha> main`.
**Why:** on 2026-11-04 the topic sessions-folder-size said the 10:29 Mac restart ran the 28-day keep for the runners'
id files. This checkout was still at the main of 04:14, so the 10:33 cleanup deleted the id files from before Oct 28.
At midnight the work day learned 18.9 % instead of 11.2 %. So builds could use 17 % until Monday instead of 32 %. I
rebuilt the ids from Claude's session logs on 2026-11-05 (dev/topics/done/builds-stop-line.md).
**How to apply:** check the commit here before you give the word for a step that needs it, such as a one-time cleanup.

A hand build pushes from its own worktree, so this checkout lags until someone fast-forwards it. Since 2026-11-05,
dev/agents/build.md ends every push with `git -C "$(git rev-parse --path-format=absolute --git-common-dir)/.." merge --ff-only origin/main` (the main checkout).
**Why:** on 2026-11-05 ticket board 0.38.0 was on origin's main, but this checkout was 3 commits behind. The job session
reloaded and still saw the old board.
**How to apply:** after a hand build reports a push, check that this checkout has it (`git status -sb` shows no
"behind").
