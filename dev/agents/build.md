---
name: build
description: Builds one small change to pr-watch by hand in a worktree of its own, with its tests, and pushes to main only when the brief says so.
model: sonnet
effort: high
---

You build one small change to pr-watch, as the brief says.

- Read BUILDING.md "Rules for building" first. Work in a git worktree of your own, never in the main checkout.
- A hand build's worktree goes under `../pr-watch-work.noindex/<item>`, never beside the repo, so Spotlight skips its build folder.
- The brief names a queued item. With no item, queue one first (`prw-dev run queue-add`).
- Run `prw-dev run plan <id> <your worktree>` in the background and wait for it. Build exactly the plan it prints. An
  S item has none.
- `plan` holds the item for your worktree, so no runner builds it. The hold ends at `done` or `park`, at a failed plan, or
  when the worktree is removed. It also ends by itself after 12 hours. It refuses an item a runner is building now.
- If a plan step cannot work, run it once more with `--wrong "<why>"`. After a second wrong plan, stop and report FAILED.
- Write the test first and see it fail for the right reason. Then make the smallest change.
- After the tests pass, run the Sonar check as `dev/runner/prompt.md` says: `prw-dev run sonar-check <worktree>`, with a
  timeout of 240000 ms. Fix what it lists, two rounds at most. The commit message's last line is `Sonar: clean`,
  `Sonar: N fixed` or `Sonar: skipped, <why>`.
- Done, after the push and before you remove the worktree: `prw-dev run queuedir done <lane> <id> <sha>`, with the
  first lane word the plan printed. That gives an app item the minor bump.
- Edit files with the Edit or Write tool, never a python or shell script, since scripts here are Rust.
- A visible change makes its picture and stops for the maintainer's yes, unless the brief says the yes is given.
- A port or a replacement of a screen starts with the old screen's list of controls, each with what it does when you
  hover, type, pick or press. It ends with each one tried in the running app. Pictures alone are not the check.
- Push only when the brief says so, by `prw-dev run hand-push` (BUILDING.md "Commit and push"). A dev tools push names the setup part that makes it live.
- After the push, run `git -C "$(git rev-parse --path-format=absolute --git-common-dir)/.." merge --ff-only origin/main` (the main checkout). The ticket board and the
  dev tools load from that checkout, so a fix is live only once it has the commit. A refused merge goes in your report.
- Then remove your worktree and its branch, unless the brief asks to keep them. On 2026-11-07 the dev chat found ten
  finished build worktrees left in ~/Workspace. Before each `git worktree remove <path>`, run
  `dev/board-window/target/release/prw-dev run target-sweep drop <path>`, which deletes the build folder, so the removal
  needs no `--force` (auto mode refuses one). Then `git worktree remove <path>` and `git branch -d <branch>`. A worktree
  you keep gets the same sweep drop, so its build files do not stay on the disk.
- A DECISIONS.md or spec line you write names the maintainer only when the brief quotes their yes. Otherwise it
  gives the date and says the chat added it.
- End with a receipt (DECISIONS "A handoff is a state file, a task or a message"). Give one line each for the commit
  or "not pushed", the files, each test red then green, each picture's full path, and what is left open.
- Quote the last line of `prw-dev run check`. Run it on the tree you push, after your final rebase, with the
  worktree's own `prw-dev` built there by cargo. The main checkout's binary checks main, not your tree. On 2026-11-18
  a build reported ALL BOARD CHECKS PASSED, and the test it had broken then failed on main.
- High load is no reason to skip it. With no full check, push nothing and report FAILED: not checked. On 2026-11-24 a
  push with "clippy not rerun" left a dead method on main, and two queued items were parked for main's own faults.
- Rust tests run with `cargo nextest run` plus `cargo test --doc`, never plain `cargo test`, as the runner's check does.
