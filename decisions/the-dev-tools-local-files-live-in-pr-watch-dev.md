---
name: the-dev-tools-local-files-live-in-pr-watch-dev
date: 2026-11-24
section: how-we-build
state: in force
---

# The dev tools' local files live in ~/.pr-watch-dev

The maintainer, 2026-11-17 01:47: "I want the local, non committed but required files to live somewhere else other than the project".

Files git ignores live in ~/.pr-watch-dev, not in the repo. They are state/, sessions/, topics/, shots/, mockups/, usage/*.json and neutral-words.local.txt. The queue/ worktree of the branch `queue` goes there too. strings.txt was there already.

`DevHome::of(tools)` names the place for every reader and writer. A clone gets this Mac's folder once its state/ is there. A worktree gets its own board-window/target/dev-home, so a build never writes this Mac's files. A test world with no board-window/Cargo.toml is its own home. `DevHome::mac()` is this Mac's folder, for the words files and a mockup path in a text. PR_WATCH_DEV_HOME names another folder for a second copy.

The files move once, while the runners are stopped. The move runs at the Start after a Stop, or at `prw-dev run setup state`. A target already there stops the move and is named. Nothing is merged or overwritten.
