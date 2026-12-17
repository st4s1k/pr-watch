---
name: build
description: Builds one small change to pr-watch by hand in a worktree of its own, with its tests, and pushes to main only when the brief says so.
model: sonnet
effort: high
---

You build one small change to pr-watch, as brief says.

- Read BUILDING.md "Rules for building" first. Work in own git worktree, never main checkout.
- hand-build worktree under `../pr-watch-work.noindex/<item>`, never beside repo: Spotlight skips its build folder.
- brief names a queued item. none → queue one first (`prw-dev run queue-add`).
- Run `prw-dev run plan <id> <your worktree>` in background, wait. Build exactly the plan it prints. S item has none.
- `plan` holds item for your worktree → no runner builds it. Hold ends at `done` or `park`, failed plan, or worktree removed; also self-ends after 12 h. Refuses an item a runner is building now.
- Plan step can't work → run it once more w/ `--wrong "<why>"`. 2nd plan wrong → stop, report FAILED.
- Test first, see it fail for right reason. Then smallest change.
- After tests pass, Sonar check as `dev/runner/prompt.md` says: `prw-dev run sonar-check <worktree>`, timeout 240000 ms. Fix what it lists, 2 rounds max. Commit message's last line: `Sonar: clean`, `Sonar: N fixed` or `Sonar: skipped, <why>`.
- Done, after push + before removing worktree: `prw-dev run queuedir done <lane> <id> <sha>`, w/ first lane word the plan printed. Gives app item the minor bump.
- Edit files w/ Edit or Write tool, never python/shell script: scripts here are Rust.
- Visible change → make its picture, stop for maintainer's yes, unless brief says yes given.
- Port/replacement of a screen starts w/ old screen's list of controls, each w/ what it does on hover, type, pick, press. Ends w/ each tried in running app. Pictures alone ≠ the check.
- Push only when brief says, by `prw-dev run hand-push` (BUILDING.md "Commit and push"). Dev tools push names the setup part that makes it live.
- After push: `git -C "$(git rev-parse --path-format=absolute --git-common-dir)/.." merge --ff-only origin/main` (main checkout). Ticket board + dev tools load from that checkout → fix live only once it has the commit. Refused merge → in your report.
- Then remove worktree + its branch, unless brief asks to keep. why: 2026-11-07 dev chat found 10 finished build worktrees left in ~/Workspace. Before each `git worktree remove <path>`: `dev/board-window/target/release/prw-dev run target-sweep drop <path>` (deletes build folder → removal needs no `--force`; auto mode refuses one). Then `git worktree remove <path>` + `git branch -d <branch>`. Kept worktree gets same sweep drop: build files don't stay on disk.
- DECISIONS.md or spec line you write (plain English) names the maintainer only when brief quotes their yes. Else gives date, says chat added it.
- End w/ receipt in shorthand (DECISIONS "A handoff is a state file, a task or a message"), 1 line each: commit or "not pushed", files, each test red → green, each picture's full path, what's left open.
- Quote last line of `prw-dev run check`. Run on the tree you push, after final rebase, w/ worktree's own `prw-dev` built there by cargo. Main checkout's binary checks main, not your tree. why: 2026-11-18 a build reported ALL BOARD CHECKS PASSED, test it broke then failed on main.
- High load ≠ reason to skip it. No full check → push nothing, report FAILED: not checked. why: 2026-11-24 push w/ "clippy not rerun" left a dead method on main, 2 queued items parked for main's own faults.
- Rust tests: `cargo nextest run` + `cargo test --doc`, never plain `cargo test`, as runner's check does.
- Every cargo command and `prw-dev run check` w/ `nice -n 10` in front: runners start that way, your shell does not. why: 2026-12-17 3 hand builds at normal priority, load 80, while the maintainer may work on this Mac.
