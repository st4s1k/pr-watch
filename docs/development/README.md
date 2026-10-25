# Development

The tests, how the code is laid out, trying the pages by hand, the pictures, building the app, and releases.
Back to the [README](../../README.md).

> Working on pr-watch itself? Start with [`WORK.md`](../../WORK.md): status, queue and rules, so any session can
> pick up.

## Tests

Nothing in the tests reaches GitHub or launchd, and nothing is left behind: `tests/run.sh` gives the tests their own
temp folder and fails if anything is left in it.

```bash
tests/run.sh                      # everything: decisions, errors, server API, pages, installer, watcher, updates, reference repos, the app (about 13 min at TEST_JOBS=4)
tests/run.sh test_server          # one module; also e.g. test_install.Installer.test_dry_run_changes_nothing
tests/run.sh errors.tests         # a feature's own tests (bin/errors/tests/), on the test kit: seconds
tests/run.sh --changed bin/errors/model.py   # the tests that cover those files (tests/changed.py)
TEST_JOBS=1 tests/run.sh          # one job at a time
```

- **Side by side**: each test class runs in parts of 6 tests (12 for a class with a shared `setUpClass`, which runs
  once per part), one job per part, as many jobs at once as the Mac has CPU cores minus one (`TEST_JOBS` sets another
  number). Each job's output comes whole, in a fixed order; a failed one's at the end.
- **Classes that only read**: a class whose tests only read (`ReadOnly`, `tests/readonly.py`) makes its sandbox and
  starts its dashboard once in `setUpClass` and runs as one part. After each of its tests, the sandbox's files and the
  changes the fakes were asked for must be as they were: a test that writes fails, naming what it changed, and goes in
  a class with a sandbox per test.
- **Compiled once**: Python modules are compiled once at the start of a run, into a folder of the run that every test
  process reads (`tests/bytecode.py`). Each sandbox has a fresh HOME, and Apple's python3 keeps its bytecode cache
  in HOME: without the shared folder, each process compiled everything it imported again.
- **Sandboxes**: each test runs in a new temporary HOME (`tests/sandbox.py`), with dashboard ports of its own.
  `box.install()` is `./install.sh --no-app --no-wait` with the watcher loaded but not run: the first sandbox of a run
  that starts a given way runs it, every other one that starts the same way gets a copy of what it did, every path
  moved to its own folder (`tests/installs.py`; a copy that names another folder fails the install).
  `tests/test_install.py` still installs from scratch. The git repos `tests/test_update.py` starts from (a copy of
  this repo, committed and tagged, a bare remote and a clone) are made the same way: once per run, packed, and
  copied into each sandbox with its paths moved (`tests/repocopies.py`).
- **The fake gh** (`tests/fake-gh/`) answers from the JSON in `tests/fixtures/`, and writes every change it would make
  (reviews, dismissals, logins, releases) to a log instead of sending it. Its code is a module, `fakegh.py`, which the
  `gh` command starts without site-packages: read compiled, importing only what a call uses (a third less CPU per call;
  a watcher cycle that starts a pass makes about eighty calls).
- **Other fakes** there: `launchctl`, `osascript`, `swiftc`, `lipo`, `terminal-notifier`, `open`, `brew`, `tmux`, and
  `claude` (it plays a background review pass: done, hung, waiting at a question, or failed; or a Claude Code that is
  not logged in). `codesign` is the real one, but can name a signing team. The fake `tmux` is a module too,
  `faketmux.py`, started the same way (a watcher cycle that starts a pass makes about twenty calls).
- **No notification on the screen**: a test never shows a notification on the Mac. Each job's notifications go to
  a log of its own (`PR_WATCH_NOTIFIER_LOG`; `tests/sandbox.py` sets one for a module run without `tests/run.sh`),
  and `tests/noscreen/` comes first on its PATH: its `osascript` and `terminal-notifier` refuse and fail the job,
  naming what it would have shown.
- **The app**: `tests/test_app.py` builds the real app with `/usr/bin/swiftc` (skipped without it).
- **The pages**: `tests/test_pages.py` runs the dashboard pages in headless Google Chrome (its own profile folder, a
  mock keychain); without Chrome they are skipped. Each part starts one Chrome, killed at its end (on its own it takes
  10 s to quit once a page has run); each test's page is a private window of its own (a browser context: its own
  cookies, storage and cache), so no test sees what an earlier one left.
- **The budget**: `tests/run.sh` says the tests' minutes, then counts the installs, dashboard starts and Chrome
  starts (`tests/budget.py`) and, after
  a full run, holds them to `"suite"` in `tests/architecture.json`: more fails, fewer says how to lower it
  (`python3 tests/budget.py --lower <installs> <dashboard starts> <Chrome starts>`). It also says the waits that gave
  up (60 s each for nothing; the job's output has a "gave up waiting: <file>:<line>" line for each) and the ten
  slowest tests: each job runs its tests through `tests/slowest.py`, which runs them as `python3 -m unittest` does and
  writes down each test's seconds. That is where the next cut of the run's time starts.
- **A busy Mac**: a test waits for what it checks, never for a time. `box.wait_for(...)` and `page.wait(...)` return
  as soon as it holds and give up only after 60 s; `box.within(check, seconds)` is for "nothing happens in that time".
  `alive(pid)` is false for a process that ended but that its parent (often the test) has not waited for yet. A test
  that changes the page's state drops a read still on its way (`acted++`); config edits are written whole, as pr-watch
  writes them. A Chrome that dies while it starts is started once more, and one that stops answering is replaced at
  the next page.

## How the code is laid out

The rules are in [`DECISIONS.md`](../../DECISIONS.md) ("How we build"); the guard tests hold them.

- **Three layers** ([`ARCHITECTURE.md`](../../ARCHITECTURE.md)): `bin/core/` touches the outside world (the clock,
  files, the log, GitHub) and imports only core; each feature is a plugin in `bin/<name>/` (`api.py`, `README.md`,
  its `tests/` on the test kit `tests/kit.py`), the errors feature first; the rest of `bin/` and `dashboard/` only
  wires. `tests/test_layers.py` fails an import that goes up, into a feature's insides, or round in a circle.
- **The dashboard's components** live in `dashboard/ui/<part>/`: `<part>.js` (one Preact component, written with htm:
  `${value}`, never `{value}`) and `<part>.css` (in `@layer components`, colours as `var(--…)` only). Preact and htm
  are one vendored file, `dashboard/vendor/preact-htm.js` (about 5 KB gzip); no package manager, no build step.
- **`dashboard/ui/api.js`** is the page's one way to the server (`api.get`, `api.post`, `api.listen`); **`store.js`**
  holds what each component shows, one slice each: the page's read puts the slices, and a component renders again
  only when its own slice changed. **`tokens.css`** holds every theme's colours, the spaces and the radii.
- **`dashboard/ui/button/`** is every button's look: the variants `primary`, `danger`, `linkbtn`, `icon`, `ghost` and `xmark` (the close mark)
  (no class is the plain one) and the sizes normal and `small`, all from the `--btn-*` tokens. A part picks a variant and
  a size and styles none of it; a new look is a new variant there. `tests/test_architecture.py` counts the button
  styling left in other files and lets it only go down.
- **Push, not poll**: `dashboard/stream.py` serves `GET /api/stream` (Server-Sent Events) and `dashboard/watched.py`
  names the files it watches and what kind of change each is. The page listens through `api.listen`; a kind with a
  slice patches it, any other makes one read. A file a read of `/api/status` writes must never be watched.
- **`dashboard/pages.py`** puts each page together: the tokens, `fonts.css`, `common.css`, `common.js`, then
  `vendor/preact-htm.js` and the `ui/` files in the order it lists. A new file in `ui/` goes into that list. The fonts
  (Ubuntu Sans for titles, Noto Sans for the rest, `--font-title` and `--font-text`) are in `dashboard/fonts/` with
  their licences, served by `dashboard/fontfiles.py`.
- **The gallery**: `/gallery` on the dashboard shows every component in each of its states (the `states` it gives
  `part()`), side by side; `&theme=cosmic` in another theme, `&only=repos` one component. Only on the Mac. A new
  component is not done without its states there; `tests/test_components.py` renders the gallery in every theme and
  fails on an error, a cut text or a colour too faint to read. Each state is 340 px wide, the panel's; a component the
  page draws wider (Settings' Rules, 694 px) gets its page's width in the gallery's `WIDTH`.
- **The guard tests** (`tests/test_architecture.py`): the big files only shrink; `gh` is started only by
  `core/github.py`'s `gh_run`; the time is read through `core/clock.py`'s `clock()`; colours stay in the tokens; the page loads no more
  code than before. Each count is a ratchet in `tests/architecture.json`: when a change brings one down, run
  `python3 tests/test_architecture.py --lower` and commit the lower baseline with it. A new source file stays within
  400 lines.
- **The budgets** (`tests/test_components.py`): the dashboard's render ≤ 150 ms, a change to one component ≤ 16 ms,
  the panel's render ≤ 80 ms; the always-loaded third-party code ≤ 15 KB gzip. The terminal's xterm.js loads only
  when a terminal opens.

## Trying the pages by hand

Against the fixtures:

```bash
tests/sandbox.py --keep -- /usr/bin/python3 dashboard/server.py                          # dashboard
tests/sandbox.py --keep --no-config -- /usr/bin/python3 dashboard/server.py --setup      # setup page
```

- Each prints its URL; open it in a browser, stop with Ctrl-C.
- `--keep` leaves the temporary HOME (its path is printed first). The fake gh's log of would-be changes is
  `.fake-gh/mutations.log` there.
- The fixtures are described in `tests/fixtures/default/README.md`.

## The pictures

The README and docs pictures are taken in headless Chrome, from the fixtures, and again at each release
(`bin/release.sh`).

- `docs/development/make-theme-preview.sh` builds `docs/using/themes/themes.png`: one shot per theme, cut into
  diagonal slices by an HTML page.
- `docs/development/draw-ticket-states.py` draws `docs/how-it-works/ticket-states/README.md` and its picture
  `states.svg` from the tables (`bin/tickets/states.py`, `prstates.py`) and their places (`statelayout.py`); a test
  fails when a file is not the one the tables draw.
- `docs/development/make-screenshots.sh` takes the others, in the Spring Night theme: the dashboard, one repo's
  tab, each part of the dashboard (`<part>.png` or `<part>-<what>.png`: the header and its check menu, the cards,
  My PRs, the review queue, Repos, Recent, Errors, the Logs sheet at Activity and at Events, the phone, the tour,
  What's new), the menu-bar panel and a sheet of its states, the update dialog, the setup page, and each section of Settings (every
  one in the page's `SECTIONS`, as tall as it is, as `settings-<section>.png`) with a rule being made. It seeds what
  the fixtures lack (two errors, a private review, a review queue) in its own sandbox. `--help` lists each picture.
- Both show the version given in the header (default: the last release tag). For the same version, they give the
  same pictures again when nothing on the pages changed.
- Each picture lives in the folder of the doc that shows it (`docs/<doc>/` or `docs/<doc>/<part>/`; the README
  links to it there). A new `settings-<section>.png` goes to `docs/configuration/<section>/` once that folder is
  there; a new `<part>.png` or `<part>-<what>.png` to `docs/using/<part>/` (the longest part that fits); another
  new one to `docs/using/` until it is moved to its doc. Both scripts and `bin/release.sh` put them there by that
  rule. A new section of Settings needs its folder and page, a new part of the dashboard its folder, page and
  picture, a new control in the header or on a card its words on its part's page: `tests/test_docs.py` says so.

By hand, after a change to the pages:

```bash
docs/development/make-theme-preview.sh --version v1.2.0   # docs/using/themes/themes.png
docs/development/make-screenshots.sh --version v1.2.0     # the others, each into its doc's folder
```

## Building the app

`bin/build-app.sh` builds the app (`app/*.swift`: `main.swift` starts it, `PRWatch.swift` is the app,
`Stream.swift` the server's event stream for the menu-bar icon, `Summary.swift` what that icon shows) and the DMG into
`dist/` and prints the SHA-256. It also builds `bin/prw` with cargo: no cargo stops it (`dev/setup.sh rust`
installs it). A release needs swiftc.

Each release gets its DMG twice over:

- `bin/release.sh` builds it on the maintainer's Mac and attaches it.
- `.github/workflows/release-dmg.yml` builds it on a macOS runner (`macos-latest`, or the label in the repo variable
  `MACOS_RUNNER`), signed and notarized when the Developer ID secrets are set, and replaces it.

## The changelog

Every change adds a `### <title>` under `## Unreleased` at the top of `CHANGELOG.md`, then one to four bullets
starting with **Added**, **Changed** or **Fixed**. That is what people read before they update. The sections from
before releases (`## <date> · <title>`) stay as they are.

## Releases

`bin/release.sh v1.2.0` cuts a release.

**It checks first:**

- The working tree is clean, and this copy is level with the upstream branch.
- `v1.2.0` is newer than the last release, and `## Unreleased` says something.
- `gh` is logged in to the remote's host.

**Then:**

1. It runs `tests/run.sh`.
2. It takes the pictures again (`make-theme-preview.sh` and `make-screenshots.sh` here, with `v1.2.0` in the
   header), into a temp folder. Without Google Chrome they stay as they are. A picture script that fails stops the
   release like a failing test, with its log.
3. It checks that the upstream branch did not move meanwhile.
4. It turns the heading into `## v1.2.0 · <date>` and commits it with the pictures that changed (the ones with the
   header every time: it shows the new version) as "Release v1.2.0", and tags that commit `v1.2.0`.
5. It builds the desktop app from it, and pushes both. The build checks the DMG opens (`hdiutil verify`); a broken
   one stops it.
6. It creates the GitHub release (`gh release create`) with that section as its notes, as a draft until the DMG and
   its `.sha256` are attached (`gh release upload`), then publishes it.
7. It runs this copy's own step after a release, if `git config prwatch.afterRelease` names one (a command, run from
   the repo's top folder). A step that fails only warns.

If the build or the push fails, it takes the commit and the tag back: nothing is released; run it again.

**Options:**

- `--dry-run` does every check, the pictures (into a temp folder: it lists the ones that would change) and the DMG
  build too, and changes nothing.
- `--no-dmg` releases without the app (published at once; the workflow attaches the DMG).
- `--no-pictures` keeps the pictures as they are.
- `--prerelease` publishes it as a beta (a pre-release on GitHub): only installs with ⚙ Settings → Updates → Beta
  updates on take it.
- `bin/release.sh --promote vX.Y.Z` makes that beta a full release (and GitHub's Latest) once its full tests
  passed, in one GitHub call that is never sent twice; it runs no other check.
