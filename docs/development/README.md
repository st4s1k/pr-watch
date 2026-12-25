# Development

The tests, how the code is laid out, building the app, and releases.
Back to the [README](../../README.md).
> Working on pr-watch itself? Start with [`BUILDING.md`](../../BUILDING.md), the rules for building, and `~/.pr-watch-dev/topics/`, so any session can
> pick up. The tools under `dev/` (the queue runner, the dev board): [Dev tools](dev-tools.md); how the code is laid out: [Architecture](architecture.md).
> Developer edition runs against your own clone or fork. Report bugs or suggest features in [GitHub Issues](https://github.com/st4s1k/pr-watch/issues), and send code changes as pull requests ([CONTRIBUTING.md](../../CONTRIBUTING.md)).

![PR Watch Developer edition in Spring Night showing runner lanes, violet dev rails, and usage pace charts](devboard.png)

## Tests

The program is Rust (`crates/`, one cargo workspace at the repo's root); run its tests there with cargo by its path (`$HOME/.cargo/bin/cargo`), never through PATH:

```bash
cargo fmt --check
./dev/board-window/target/release/prw-dev run lints .   # clippy; every warning fails
cargo nextest run                      # all tests; one test: cargo nextest run -p ticket-workflow -E 'test(release_cut)'
cargo test --doc                       # doctests (nextest runs none)
```

- **The CLI programs**: the tests of `ticket-workflow` (`crates/ticket-workflow/tests/testsuite/`) are one test program. Each test starts
  `ticket-workflow` in a sandbox (`crates/testkit`): a temp state folder with a `config.json`, a temp HOME, and a PATH that finds
  only the fakes.
- **The fakes** are small Rust programs (`crates/testprograms`), so they run on Mac, Windows and Linux: `fake-claude`, `fake-agy`, `fake-installer`, `fake-docker`, `fake-tty` and `fake-security`; `FakeGithub` and `FakeJira` are HTTP servers inside the test.
- **Nothing real**: a test never reaches GitHub, Jira, launchd or the Mac's screen (`whole_app.rs` block `nothing_real`).
- **The release cut**: `updates.rs` block `release_cut` runs `bin/release.sh` against a local bare remote with a stub `prw-dev`.
- **Python stays gone**: `crates/codeguard/tests/code.rs` block `python_gone` fails when a `.py` file outside `dev/`, a `skills/` folder, or a name of a
  deleted file in these docs, the README or the build scripts comes back.
- Windows, Linux, and macOS (two jobs, `macos-1` and `macos-2`) run the full test suite on GitHub Actions nightly at 03:00 UTC and on release suites (`.github/workflows/rust.yml`).

## How the code is laid out

The rules are in [`DECISIONS.md`](../../DECISIONS.md); [Architecture](architecture.md) is the map.

- **`crates/adapters`** touches the outside world (files, git, GitHub's HTTPS API with your token and no `gh`, Claude, the state folder), and the database is in
  `crates/store`; each feature is a crate in `crates/features/<name>` that uses only what its `Cargo.toml` names; `crates/pr-watch` and `crates/ticket-workflow` turn words and flags into
  calls; `crates/host` is the session host.
- **The window** is drawn by `crates/window` on the shared toolkit `crates/ui`: the theme, the parts, the
  tables and the UI kit pane that shows every part in each state. The single app process (`pr-watch-app`) reads `prw-backend` in-process with no separate server and draws no page; there is no web page and no web UI kit any more.
- **The window's profile** ([window-profile.md](window-profile.md)) says how long each screen takes to draw a frame and where
  the time goes. A dev build (`--features dev`) opens puffin's frames with F12. A test holds each screen to its limit.

## Building the app

`prw-bundle` (`cargo run --release -p prw-bundle --`) builds the app and the DMG into `dist/` and prints the SHA-256. The app's program is `pr-watch-app`,
the egui window and in-process backend; it is built with cargo, with the session host: no cargo
stops it (`prw-dev run setup rust` installs it). No Swift, no Xcode. The app carries `pr-watch-app`, `pr-watch`, `ticket-workflow`, the session host,
`skills-prw/` and a few data files; no script and no Python and no web page.

Each release gets its desktop and CLI files:

- `bin/release.sh` builds the macOS DMG and tools on your Mac and attaches them.
- `.github/workflows/release-build.yml` builds the same files on GitHub's Macs and publishes nothing. It starts only on a call
  with a version: by `bin/release.sh` while the repo variable `RELEASE_BUILDS` is `on`, or by hand. It compiles the editions
  side by side and leaves the files as the artifact `release-files` of its run for one day. Its head comment says how to try it.
- Called with `others`, it also builds `PR-Watch-<version>-windows-x86_64.zip`, `PR-Watch-<version>-linux-x86_64.tar.gz`,
  standalone CLI binaries and `.sha256` checksums on `windows-latest` and `ubuntu-latest`, as the artifacts
  `release-files-windows` and `release-files-linux`.

## The changelog

Every change adds a `### <title>` under `## Unreleased` at the top of `CHANGELOG.md`, then one to four bullets
starting with **Added**, **Changed** or **Fixed**. That is what people read before they update. The release cut moves that
section to `changelog/vX.Y.Z.md` and leaves one line for it in `CHANGELOG.md`, under its month. The sections from before
releases are in `changelog/<date>.md`.

## Releases

`bin/release.sh v1.2.0` cuts a release.

**It checks first:**

- The working tree is clean, and this copy is level with the upstream branch.
- `v1.2.0` is newer than the last release, and `## Unreleased` says something.
- A GitHub token for the remote's host is in the Keychain.

**Then:**

1. It runs the tests (`cargo nextest run` and `cargo test --doc` at the repo's root, or the command in `RELEASE_TESTS`).
2. It checks that the upstream branch did not move meanwhile.
3. It moves `## Unreleased` to `changelog/v1.2.0.md` as `## v1.2.0 · <date>` and commits that as "Release v1.2.0". From that commit it builds PR Watch, PR Watch Plus, and PR Watch (Dev), each as a DMG and a zip, plus `pr-watch` and `ticket-workflow`.
4. It verifies each DMG opens with `hdiutil verify`. Then it tags that commit `v1.2.0` and pushes both.
5. It creates the GitHub release with `prw-dev run github-release` (using the Keychain token) and that section as its
   notes, as a draft until the DMGs, the zips, `pr-watch`, `ticket-workflow` and their `.sha256` are attached, then publishes it.

If the build or the push fails, it cleans up uncommitted changes and takes back any unpushed commit or tag. Nothing is released, so run it again.

**Options:**

- `--dry-run` does every check and the DMG build too, and changes nothing.
- `--no-dmg` releases without the app (published at once; the workflow attaches the DMG).
- `--prerelease` publishes it as a beta (a pre-release on GitHub): only installs with Settings › General ›
  Advanced › Beta updates on take it.
- `--resume` builds and uploads files for an existing draft tag and publishes it without creating a new tag.
- `bin/release.sh --promote vX.Y.Z` makes that beta a full release (and GitHub's Latest) once its full tests
  passed, in one GitHub call that is never sent twice; it runs no other check.
