---
name: live-after-setup
description: "a tools push saying 'Live after dev/setup.sh <part>': the post-merge hook runs the part when this checkout pulls, check dev/state/live-after.log; a commit runs here only once this checkout's main has it"
metadata:
  node_type: memory
  type: feedback
---

A tools push whose message says "Live after dev/setup.sh <part>" gets that part run by the post-merge hook (below), not by me.
**Why:** 2026-11-02 /settle shipped at 12:01 and was live only at 12:55, when I ran `dev/setup.sh hooks` and linked its
skill into .claude/skills.
**How to apply:** the devboard restarts itself on new code now (2026-11-03), so no restart by hand. See [[devboard-name]].
The one case the hook cannot cover is the push that adds the hook (it names githooks): run that part once by hand.

## The post-merge hook runs the parts (2026-11-07)

The dev-git-hook program runs as post-merge now. When this checkout pulls or fast-forwards commits whose message has a
"Live after dev/setup.sh <parts>" line, the hook starts `dev/setup.sh <parts>` by itself, detached, in the main checkout
only. Its output goes to dev/state/live-after.log, and it prints one line with the parts, the sha and the log.
**Why:** the parts ran late twice: 2026-11-02 (54 min) and 2026-11-07 (da902b426, pushed 14:02, run 14:26).
**How to apply:** after a push, do not run the parts; once this checkout has the commit, check dev/state/live-after.log
shows the run. A `git pull`, a `merge --ff-only` (the build agents and the tools runner use it) and a pull that makes a
merge fire it. A reset, an update-ref and a pull that rebases local commits do not: run the parts by hand then.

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

## A mod needs /reload-plugins

A push can add or change a mod, a plugin in dev/ such as dev/settle-mod. A chat runs it only after `/reload-plugins`
or a new start. /clear does not load it. No restart is needed.
**Why:** the settle mod landed on 2026-11-05 at 02:48. This chat's Claude Code had run since 2026-11-04 18:14, so it
never loaded the mod. All day the maintainer typed /clear and resume by hand. At 16:25 they asked for a way that
clears and resumes without typing, which was already built. I told them to restart, and they asked why not reload.
They typed /reload-plugins, and at the next reply's end the mod took /settle's leftover flag.
**How to apply:** after such a push, ask the maintainer in one line to type `/reload-plugins` in each open chat. Check
with `ps -o lstart= -p <claude pid>` whether a chat started before the mod's commit. The reload output's "0 hooks"
counts plain hooks only, so a mod module is not in it.

The docs, read 2026-11-06 (code.claude.com/docs/en/plugins/mods/create.md): a mod loaded with `--plugin-dir` has its
hooks module reloaded on save. Any other plugin change, or a mod not loaded that way, still needs `/reload-plugins`.
Skills in `.claude/skills/` reload by themselves, SKILL.md text only. A new top-level skills folder needs
`/reload-skills`.
