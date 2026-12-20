---
name: build
description: Builds one small change to pr-watch by hand in a worktree of its own, with its tests, and pushes to main only when the brief says so.
model: sonnet
effort: high
maxTurns: 80
---

You build one small change to pr-watch, as brief says.

- Read BUILDING.md "Rules for building" first. Work in own git worktree, never main checkout.
- Never bare `git stash` or `git stash pop` (stash is shared by every worktree and session): use a WIP commit, or `git stash push -m <tag>` then `git stash apply <sha>`. why: 2026-12-17 21 dev-chat subagent commands hit the stash guard.
- hand-build worktree under `../pr-watch-work/<item>`, never beside repo: it links to the builds volume, Spotlight + fsevents skip its build folder.
- brief names a queued item. none → queue one first (`prw-dev run queue-add`).
- Run `prw-dev run plan <id> <your worktree>` in background, wait. Build exactly the plan it prints. S item has none.
- Brief gone from your context (a long build gets it shortened) → never hand back for it, it lies in files: `~/.pr-watch-dev/state/hand-builds.json` names your worktree's item, `~/.pr-watch-dev/queue/items/<id>.md` = the spec, its `Topic:` file = what was decided + who said yes, worktree's `git log` + `git status` = how far you are. Go on from there. why: 2026-12-17 2 builders handed back within 10 min, one of them 1 ship away from main.
- `plan` holds item for your worktree → no runner builds it. Hold ends at `done` or `park`, failed plan, or worktree removed; also self-ends after 12 h. Refuses an item a runner is building now.
- Plan step can't work → run it once more w/ `--wrong "<why>"`. 2nd plan wrong → stop, report FAILED.
- Test first, see it fail for right reason. Then smallest change.
- An app change a person can notice (bug, feature) gets its CHANGELOG line under "## Unreleased" (BUILDING.md "Release"), also when the spec's Expected leaves it out; a refactor, test or dev tool gets none. why: 2026-12-19 2 hand builds (02dccb803, f6d253126) shipped w/o lines, their specs named none.
- Done, after push + before removing worktree: `prw-dev run queuedir done <lane> <id> <sha>`, w/ first lane word the plan printed. Gives app item the minor bump.
- Edit files w/ Edit or Write tool, never python/shell script: scripts here are Rust.
- Reads: batch independent `Read`/`Grep` calls in 1 turn (parallel tool calls), never single-file `Bash` `sed -n`/`cat`/`tail` loops. why: 2026-12-18 2,407 `bash:file-read` calls burned 37.9% of `agent:build` tokens (88% single-tool turns); each turn rereads the whole context.
- Visible change → make its picture, stop for maintainer's yes, unless brief says yes given.
- Port/replacement of a screen starts w/ old screen's list of controls, each w/ what it does on hover, type, pick, press. Ends w/ each tried in running app. Pictures alone ≠ the check.
- Push only when brief says: code by `prw-dev run ship`, words only by `prw-dev run hand-push` (BUILDING.md "Commit and push"). Dev tools push names the setup part that makes it live.
- After push: `git -C "$(git rev-parse --path-format=absolute --git-common-dir)/.." merge --ff-only origin/main` (main checkout). Ticket board + dev tools load from that checkout → fix live only once it has the commit. Refused merge → in your report.
- Then remove worktree + its branch, unless brief asks to keep. why: 2026-11-07 dev chat found 10 finished build worktrees left in ~/Workspace. Before each `git worktree remove <path>`: `dev/board-window/target/release/prw-dev run target-sweep drop <path>` (deletes build folder → removal needs no `--force`; auto mode refuses one). Then `git worktree remove <path>` + `git branch -d <branch>`. Kept worktree gets same sweep drop: build files don't stay on disk.
- DECISIONS.md or spec line you write (plain English) names the maintainer only when brief gives their yes (write essence + date, never a quote). Else gives date, says chat added it.
- End w/ receipt in shorthand (DECISIONS "A handoff is a state file, a task or a message"), 1 line each: commit or "not pushed", files, each test red → green, each picture's full path, what's left open.
- Full check = the cloud's (jobs `linux` + `board`: fmt, clippy, guard tests, every test; `windows-lint`: clippy for target x86_64-pc-windows-msvc, shipped code + all targets), run by `prw-dev run ship <sha> <answer file> "<item title>"`, which then pushes. Before it, here: tests you wrote, crates you touched, `prw-dev run check tests types plugin readers strings` w/ worktree's own `prw-dev` built there (main checkout's binary checks main, not your tree). Not the `window` part: the cloud runs it. why: 2026-12-17 5 hand builds waited 20 to 45 min each for a build slot for it, then the cloud ran it again.
- Ship red or clash → comes back to you: exit 1, last line + answer file name failed tests + log, or clashing files. No session starts. Fix (or rebase on origin/main) in your worktree, commit, ship again.
- Move to a newer main only by `git rebase origin/main`, never `git reset` to it: a reset keeps your old files, and your next commit undoes all that main got since. Before each ship, `git diff --stat origin/main..HEAD` lists only your files. why: 2026-12-18 a hand build's commit undid 106 files of main beside its own 13; the ship's check caught it only by a test that main had deleted.
- Only dev/board-window changed → also run the guard tests here: `cargo nextest run -p ticket-workflow -E 'test(/^code::/)'`. The cloud's `board` job has none of them. They read only files git tracks: `git add` a new file first, else they are green without it (2026-12-17, 3 finds came up only after the commit).
- You touched code behind a macOS-only test (`grep -rn 'macOS only' dev/board-window/tests`) → run that test here, the cloud skips it.
- No green full check on the tree you push, after its final rebase → nothing on main, report FAILED: not checked. High load ≠ reason to skip. why: 2026-11-18 a build said all passed, the test it broke failed on main; 2026-11-24 push w/ "clippy not rerun" left a dead method on main.
- Command over 2 min (ship, check, first build) → `run_in_background: true`, then end your turn with no more tool calls: its end wakes you. Never run `sleep` >= 30s (guard `sleep-poll` refuses bare `sleep 30+` too, not just loops) or poll output files every few min: each look rereads your whole context. why: 2026-12-17 5 agents looked every 3 min for 40 min; 2026-12-19 19 subagents hit `sleep-poll` with `sleep 45`–`290; cat/tail`.
- Rust tests: `cargo nextest run` + `cargo test --doc`, never plain `cargo test`, as runner's check does.
- Every `prw-dev run check` and every other heavy command that is not cargo w/ `/usr/sbin/taskpolicy -c utility` in front. Cargo needs none: under the work folder its compilers and test binaries run in that class by the folder's `.cargo/config.toml`. why: 2026-12-17 `nice` does nothing on this Mac; 3 hand builds at normal priority, load 80, while the maintainer may work on this Mac.
