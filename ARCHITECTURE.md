# Architecture

PR Watch is a Rust program, `prw`, one session host, the page (`dashboard/`, served by `prw serve`) and a small macOS
app shell (`app/`). The old Python app is gone; its rules live in [`DECISIONS.md`](DECISIONS.md) and in the tests.

## The map

```
Cargo.toml       the workspace; each crate's version pinned once
crates/
  core/          prw-core: the only crate that touches the outside world (clock, files, git, gh, Claude, Jira,
                 the state folder, pr-watch.db), each with a stand-in for tests
  features/<x>/  one crate per feature, prw-<x>: its tables, words, routes and check steps; it uses only the
                 crates its Cargo.toml names, so a circle does not build
  host/          "PR Watch Session": the session host (a terminal per Claude session), from prw-core's session module
  prw/           the top, a binary only: it wires the words and the server; its tests (tests/testsuite) are one program
  testkit/       the tests' kit: the sandbox and the fakes (gh, claude, tmux, launchctl, Jira); depends on no prw crate
dashboard/       the page: Preact components in ui/<part>/, tokens, fonts; prw serve serves them as they are
app/             the macOS app shell (Swift): the window and the menu bar; it starts prw
skills-prw/      the skills PR Watch ships, in prw's words
presets/         the built-in team presets
plugins/         the ticket board, a Claude Code plugin
bin/             build-app.sh (the app and its DMG) and release.sh (the release cut)
dev/             the development tools (the queue runner, the devboard, specs); never shipped
```

## Rules the code follows

- **Three layers**: `core` touches the outside world; a feature reaches it only through core; `prw` only wires.
- **One owner per fact**: state lives in `pr-watch.db`, written in one transaction each; a worker or a page never
  keeps its own copy.
- **State machines are tables**: a new state is a row, an enum case the compiler makes every `match` handle.
- **Every outside write goes through an adapter's write side** (a GitHub write, a git push, a Jira write, a
  notification), and has its own test: `prw` run as a program with the fakes, which log what they were asked to do.
- **The page's one way to the server** is `dashboard/ui/api.js`; each component reads one slice of `store.js`.
- **No script ships**: what a script did is a `prw` command, and a skill that called a script calls the command.

How to run the tests and cut a release: [Development](docs/development/README.md).
