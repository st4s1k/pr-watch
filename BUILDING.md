# Building pr-watch: the rules

The rules for every builder, Claude or not. Items live in `~/.pr-watch-dev/queue/<lane>/` on the `queue` branch; the open topics are
`~/.pr-watch-dev/topics/<name>.md`. Why things are the way they are: `DECISIONS.md` lists them and `decisions/<name>.md` holds each (add a
decision the day the maintainer settles it, with its reason, when it passes the bar at the top of that file: a new file
and its line in the list, in one commit). What shipped: `CHANGELOG.md` and
`git log`.

## Rules for building

### How to build

- The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
  releases; the watcher runs as `local.pr-watch`. This checkout is for development only: never run `prw install` here
  and never start its dashboard (its `config.json` is unused); the tests run in sandboxes. To deliver: push to
  `main`; a push of the app, bugs or Refactor lane cuts a release at once, and the app offers it.
- Start a new session every 2 or 3 queue items (a long session rereads a big context at every reply); before ending
  one, the topic file in `~/.pr-watch-dev/topics/` says exactly where things are.
- Build in a worktree on a branch, directly in a Claude session opened here (`claude` in the clone), never from a session in a service repo. No build workflow from one.
- A hand build's worktree goes under `../pr-watch-work/<item>`, never beside the repo: that folder links to the builds volume, where Spotlight and the fsevents log skip its build folder.
- Items that touch different files may build side by side, each in its own folder `../pr-watch-<item>` on a branch
  named after it. A running build agent is never messaged directly: that starts a second copy
  editing the same files. A new yes reaches it only through `queuedir join`, built in its check.
- The item's text is the spec: its Where, its Fix steps, its Test.
- Code reads like the code around it: its naming, its idiom. It carries no comments, neither `//` nor `///` (DECISIONS "The code carries no comments", 2026-11-24). A file holds one type with all its
  impls; over about 800 lines it splits by type (DECISIONS "The code is types with methods", 2026-11-13). Shared tokens for sizes and colours, shared components (`crates/ui`), no raw values.
- A tuple with two or more fields of the same type is a struct with named fields, so a swap does not compile (2026-12-05).
  The code check refuses a new type alias of such a tuple.
- The code is a joy to read: types with methods, one job per module, each change in the place that already owns that
  job (DECISIONS "The code is types with methods"). A new side door, a widened guard or a relay to another session is
  a workaround: stop and say which owner should do it (the maintainer, 2026-11-09).
- Remove before you add: first delete the code, file or step the item makes unneeded, then build the rest. Same
  features, less code.
- Every step gives the same result when run twice: a runner step, a `prw` command, a write to saved state. A rerun
  after a crash or a timeout finds the work done and goes on; it never posts, pushes or adds a thing twice.
- Two writers on one piece of saved state: split it first (one file or key per writer), then lock only what is still
  shared.
- PR Watch assumes no repo language or build tool: only Git, GitHub, Jira, Claude Code, tmux, macOS.
- A change people can see needs a rendered picture and the maintainer's yes before it is built; its docs page
  follows it. Pictures: the egui window drawn headless by egui_kittest (the egui skill, rule 4), never a visible
  window; saved under `~/.pr-watch-dev/mockups/<name>/`, never in git (the dev chat added this on 2026-11-19, from ~/.pr-watch-dev/topics/no-default-presets.md; the web page and its Chrome pictures went on 2026-11-23, part 36 of the egui window, the dev chat changed it).
- Before calling a feature done, check: can the user do this without leaving the dashboard?
- A commit to main that touches the files of a running tools build makes that build's merge refuse and the item parks
  (2026-10-10: a hand fix in a test file and a plugin version bump). Wait for the build to ship, or rebase the parked
  branch at once. Commit first, then `git fetch` and `git rebase --autostash origin/main`; never `git pull --autostash`
  over uncommitted edits (2026-10-13 it carried conflict markers into two runner files).
- An item's Why is in plain words with the date; the maintainer's words, word for word, go only in its Confirmed
  line (the maintainer, 2026-11-03).
- Kinds, for every queue-add and groom: bug: broken, lies, or needed a person to step in. parity: the Rust code does what the old Python app did (sorts right after bug). behaviour: works differently.
  feature: new. docs: words only, a skill's text included (an S docs item builds first). polish: looks only.

### Tests

- Every build follows the tests skill (`skills-prw/prw-tests/SKILL.md`) for the general rules. This section holds the project rules for test-first builds from 2026-10-13. A test that cannot fail first says why in the commit.
- A devboard test finds a control by its card and row, never by a count or its place. An app test builds a session id
  through `Job::name()`, never as typed text.
- Every feature in lane app ships fully tested, as decided on 2026-10-26. Each behaviour and each What you'll see and Expected line gets one test at the lowest layer with mocked traits, with no test for words or looks. The runner refuses the commit when it changes no test file, and a fix session follows.
- A bug fix: a test that fails without the change, only for PR Watch's pushes, merges, replies and state; none for
  looks.
- Keep `cargo nextest run -p <crate> -E 'test(<name>)'` for red-first TDD of each new test. Before READY, run the full test suite of every crate you edited (`cargo nextest run -p <edited-crate>`, or `cargo nextest run --manifest-path dev/board-window/Cargo.toml` for the dev board), never only a single `-E 'test(...)'` filter (why: 9 consecutive Linux CI failures were ordinary unit test failures inside edited crates that pass/fail locally in ~15-35 s, 2026-12-24). Never run the whole workspace suite: the runner's check runs it. The dev board's tests build into one binary,
  `dev/board-window/tests/all.rs`: a new test file needs its `mod name;` line there (a test fails naming a missing one), and a file's tests run alone by
  `-E 'test(/^name::/)'`. Every app crate with a `tests/all.rs` (`crates/window`, `crates/ui`, `crates/features/writing`)
  builds into that one binary too; `crates/ticket-workflow` and `crates/core` keep their tests in a folder (`crates/codeguard/tests/code.rs`, block `one_program`, names any missing `mod name;`
  line). The app has no Python tests any more
  (`crates/codeguard/tests/code.rs`, block `python_gone`, keeps it so).
- Rust tests run with `cargo nextest run` and `cargo test --doc` (doctests), for builders, agents and the devboard alike.
  The runner's check runs nextest everywhere (`dev/board-window/src/testsjob/suite.rs`, `.config/nextest.toml`, decided on 2026-11-05).
- Running sessions go on calling the new `prw` after an update, so a word or flag a session was told to use stays
  (`crates/ticket-workflow/tests/testsuite/sessions.rs`, block `session_surface`). A new word in a kind's table or a prompt or skill: add it to the
  fixture with `PRW_SURFACE_WRITE=1 cargo nextest run -p ticket-workflow -E 'test(session_surface)'`. Removing one is a conscious
  edit of `shapes/session_surface.txt`, said in the commit (the maintainer, 2026-11-05).
- A change that adds, moves or renames a control of the window edits its line in `dev/specs/controls-list.md` in the same
  commit, and adds its scene to `crates/window/tests/controls/` (DECISIONS "The window's controls list is its feature
  map", 2026-11-23). That test presses each listed control by its label.
- A commit adds no comment to a Rust file under `crates/` or `dev/`. `cargo nextest run -p codeguard -E 'test(/^code::code_comments::/)'`
  names each one (DECISIONS "The code carries no comments", 2026-11-24).
- A commit adds no swallowed store read under `crates/`. `cargo nextest run -p codeguard -E 'test(/^code::code_shape::/)'`
  catches any rise against main.
- A test never relies on what an earlier test changed. Two runs at once slow each other down: a server test can drop a
  connection under load; rerun it before calling it a failure.
- Each type is tested alone (DECISIONS "Each type is tested alone: its parts come in through traits, and its test
  mocks them", 2026-11-22): its parts come in through traits and its test mocks them. A store or file type's own test
  uses an in-memory database or a temp folder. Only an adapter's own test uses the fake gh (`crates/testkit`) in
  temporary HOMEs; nothing may reach real GitHub or the real LaunchAgent. Time-based features use the injectable clock, no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir` (otherwise macOS
  asks for a keychain on the user's screen).

### Commit and push

- One commit per item, one feature per commit: an item with several features becomes several commits. Title: the
  item's title, shortened if long. Look at the last runner commit of the same queue (`git log`) and copy its shape,
  with a version bump where the dev board has one.
- A Then goes into the decision's file in `decisions/`. A Then that changes a rule rewrites that rule's title in the
  file and in its line of DECISIONS.md, in the same commit (DECISIONS.md, top).
- Nobody writes an item into BUILDING.md. A runner build hands its CHANGELOG lines to `prw-dev run ship-docs --changelog`;
  a build by hand writes them under `## Unreleased`. App feature or bug: CHANGELOG lines, as `git show 322bc6cdf`
  does; test fix or dev tools (`dev/`): none.
- Mark the item done in the same commit, or a runner builds it again: its file moves to `~/.pr-watch-dev/queue/done/<lane>/`
  (`prw-dev run queuedir done <lane> <name> <sha7>`); no Done line anywhere. `~/.pr-watch-dev/queue/` is the worktree of
  the `queue` branch: every lane's item file changes are committed and pushed there.
- Commit messages plain; no Co-Authored-By or other AI attribution lines. The pre-commit check refuses personal or
  company names in shipped files (`prw-dev run strings`; its words are in `~/.pr-watch-dev/strings.txt`, in no repo): write "the maintainer", never a name. No personal or company
  strings in tracked files, except the pictures, the fonts and `Cargo.lock`. The same check reads the real ticket titles and
  numbers on this Mac and refuses them too, and phone numbers: in a test or a doc, invent both.
  Pre-commit and commit-msg also refuse any quote of the maintainer added to markdown files or commit messages.
  Pre-commit strips `originSessionId:` and `modified:` lines from staged `dev/memory/*.md` frontmatter.
- Push: `prw-dev run hand-push`. It fetches, rebases with `--autostash`, searches the commit for private words and starts the cloud's check of the commit. When the commit changes Rust, the quick checks (fmt, clippy, guard tests) run here beside the cloud's: a red one cancels it and stops the push. When the cloud gives no answer, the other cargo steps run here. It then takes its turn at the landing lock, checks again only when main moved, and pushes the checked commit to main under the ship lock. Never force-push.

### Release

- Every item that changes what the app ships puts its lines under `## Unreleased` at the top of `CHANGELOG.md`, in the
  form the top of that file gives (one `### <title>`, bullets starting with **Added**, **Changed** or **Fixed**). A test fix or a dev tool adds none and never cuts a release
  by itself; every cut skips when no shipped file changed since the last tag. Without that section nothing is released: the cut says
  "nothing to release" and the commit waits for the next item that has one. The cut moves the section to `changelog/vX.Y.Z.md`
  and leaves one line for it in `CHANGELOG.md`, under its month; an entry is still written under `## Unreleased`.
- A push of the app, bugs or Refactor lane cuts a release at once. A tools or tests push waits, and the watchdog cuts on a feature, or on a fix 24 h old, once the newest tag is 1 h old. To release by hand, run `./dev/board-window/target/release/prw-dev run release`. It is the
  runners' own cut: it picks the version (a feature is minor, a bug fix patch), cuts it in the clean copy
  `../pr-watch-work/release` under the ship lock, and cuts again if main moved meanwhile.
- Never run `bin/release.sh` by hand: from this checkout it skips the ship lock and the version rule, and without
  `RELEASE_TESTS=true` it runs the full suite and loads the Mac.
- After a release, `git log -1 --format=%s origin/main` says "Release vX.Y.Z": name that version in your hand-over line.

### Words

- Everything people read is plain and short: the point first, sentences under 25 words, no file names in a message
  to someone who has not seen the code. The full standard: `skills-prw/prw-writing-std/SKILL.md`; check new text with `prw writing check`.
- Talking to the maintainer: short lines, at most three per item (what is wrong, what it means, who must answer).
