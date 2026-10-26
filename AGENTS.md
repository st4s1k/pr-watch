# PR Watch: rules for an agent that is not Claude Code (Antigravity, Gemini, Codex…)

PR Watch is a macOS app that watches GitHub pull requests and runs Claude reviews. `dev/` holds its development tools
(the queue runners, the dev board, specs, notes); it never ships.

Claude Code sessions ("runners") build the queues day and night. You work beside them, by hand, so the first rule is:
never build what a runner is building, and never push while one ships.

## Read first, every session

1. `dev/notes/resume-here.md`: the hand-over, what is going on now.
2. `CLAUDE.md`, then `WORK.md`: "Resume here", "In progress", "Waiting for the maintainer", "Rules for building".
3. `DECISIONS.md`: the settled choices. List them with `grep -n '^- \*\*' DECISIONS.md`, read in full the ones your
   item touches. Never reopen one; a new decision needs the maintainer's words.
4. `dev/memory/MEMORY.md`, then the notes it lists that touch your item: how the maintainer wants the work done,
   learned over many sessions (one note per file, a Why and a How to apply in each). They were written for Claude
   Code: where a note names a Claude-only tool (agents, SendMessage, skills, /commands), follow its intent with
   what you have. A note can be out of date: when it and `DECISIONS.md` disagree, `DECISIONS.md` wins. Read them,
   do not edit them.
5. `dev/README.md` for anything under `dev/`; `docs/` for what users see.

## When you may take an item

- Only while the runners are stopped: `dev/state/STOP` exists and `dev/state/.ship.lock` does not. Check before each
  item and before each push. If `STOP` is gone, finish or drop your commit and stop.
- Or an item the maintainer names to you.
- One item at a time, the first by the queue's order unless named. Queues: files in `dev/queue/{app,bugs,tests,tools}/`
  on the `queue` branch.
- Never an item a runner has in flight (the dev board's In flight cards, `dev/state/*flight*.json`).

## How to build

- The item's text is the spec: its Where, its Fix steps, its Test. Tests first: write the test, see it fail, then the
  smallest change that makes it pass.
- Code reads like the code around it: its naming, its comment density, its idiom. Files stay small (the dev board:
  300 lines at most). Shared tokens for sizes and colours, shared components (`dashboard/ui/…`), no raw values.
- PR Watch assumes no repo language or build tool: only Git, GitHub, Jira, Claude Code, tmux, macOS.
- A change people can see needs a rendered picture and the maintainer's yes before it is built; its docs page and
  the TOUR follow it. Pictures: the real page in headless Chrome only (Chrome for Testing's headless shell, `$CHROME`),
  never a visible window; sheets with `dev/pictures/mock.py --width 1400`; saved under `dev/mockups/<name>/`.
- Check: `tests/run.sh <module or test>` with `TEST_JOBS=4` for the app; `dev/devboard/check.sh` for the dev board.
  Never the full suite: the tests job runs it on every release.

## Commit and push

- One commit per item. Title: the item's title, shortened if long. Look at the last runner commit of the same queue
  (`git log`) and copy its shape: the CHANGELOG lines, the item moved to Done, a version bump where the board has one.
- Mark the item done in the same commit, or a runner builds it again:
  - move its file from `dev/queue/<lane>/` to `dev/queue/done/<lane>/` on the `queue` branch (`./dev/run-queue.sh queuedir done <lane> <name> <sha7>`);
  - app feature or bug: add its lines to `CHANGELOG.md`, as `git show 363cae195` does;
  - test fix or dev tools (`dev/`, `tests/`): no CHANGELOG line; a tools item adds its Done line under "Done" in `dev/work.md` with the commit's short hash.
- No Co-Authored-By or AI attribution lines in commits. The pre-commit check refuses personal or company names in
  shipped files (`tests/strings.sh`): write "the maintainer", never a name.
- Push: `git fetch`, `git rebase --autostash origin/main`, `git push origin HEAD:main`. Never force-push.
- `dev/queue/` is the worktree of the `queue` branch: every lane's item file changes are committed and pushed there.

## Release

- Every item that changes what the app ships puts its lines under `## Unreleased` at the top of `CHANGELOG.md` (`### Added`,
  `### Changed` or `### Fixed`, as the last releases do). A test fix or a dev tool adds none and never cuts a release
  by itself; the hourly cut skips when no shipped file changed since the last tag. Without that section nothing is released: the cut says
  "nothing to release" and the commit waits for the next item that has one.
- The watchdog cuts a release within the hour by itself. To release at once: `./dev/run-queue.sh release`. It is the
  runners' own cut: it picks the version (a feature is minor, a bug fix patch), cuts it in the clean copy
  `../pr-watch-work/release` under the ship lock, and cuts again if main moved meanwhile.
- Never run `bin/release.sh` by hand: from this checkout it skips the ship lock and the version rule, and without
  `RELEASE_TESTS=true` it runs the full suite and loads the Mac.
- After a release, `git log -1 --format=%s origin/main` says "Release vX.Y.Z": name that version in your hand-over line.

## Never

- Touch the runners' folders (`../pr-watch-work*/`), their tmux sessions, or write to `dev/state/`.
- Act for PR Watch on GitHub or Jira (reviews, comments, merges, ticket moves).
- Delete anything without the maintainer's word; then delete outright, git is the backup.
- Edit `DECISIONS.md` except to record a decision the maintainer just made, the same day, with a Why line that quotes
  them.

## Words

- Everything people read is plain and short: the point first, sentences under 25 words, no file names in a message
  to someone who has not seen the code. The full standard: `skills/writing-std/SKILL.md`.
- Talking to the maintainer: short lines, at most three per item (what is wrong, what it means, who must answer).

## When you stop

Add to the top block of `dev/notes/resume-here.md`, so the Claude Code dev session knows what changed: "<agent>
<date time>:" then one short line per item built (its commit), each release (its version), each decision the
maintainer made with you (its `DECISIONS.md` title), and what you left unfinished and why. Commit and push it as above.
