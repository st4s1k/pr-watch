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
  prw/           the top, a binary only: `App` (src/app.rs) owns the tables and does each word, the check and the
                 server; its tests (tests/testsuite) are one program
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

- **Three layers**: `core` touches the outside world; a feature reaches it only through core; `prw` only wires. The crate
  graph is 7 deep, held by `code.rs` block `owners` (it never grows).
- **One owner per fact**: state lives in `pr-watch.db`, written in one transaction each; a worker or a page never
  keeps its own copy.
- **State machines are tables**: a new state is a row, an enum case the compiler makes every `match` handle.
- **Every outside write goes through an adapter's write side** (a GitHub write, a git push, a Jira write, a
  notification), and has its own test: `prw` run as a program with the fakes, which log what they were asked to do.
- **The page's one way to the server** is `dashboard/ui/api.js`; each component reads one slice of `store.js`.
- **No script ships**: what a script did is a `prw` command, and a skill that called a script calls the command.

The five rules of "The code is one tree of types under `App`" (DECISIONS):

1. One root type, `App`, with `App::run()`.
2. Each part owns its parts: a parent tells its children what to do, a child never calls a sibling.
3. Each type has its own verbs, and the code reads top-down from `App::run`.
4. Tell, don't ask: the caller says what it wants, the owner decides.
5. The outside world sits at the leaves in `core`, one type each: no other crate runs `gh` or `git`, starts a program or reads the clock.

Owners (strays: places outside the owner that still do the job; each has an `allow` line naming its item):

| Concept | Owner | Crate | Strays today | Removed by |
|---|---|---|---|---|
| GitHub | `Github` | core | none: `Gh::find` has one caller, `Github::find` | done |
| git | `Git` | core | `Command::new` calls, see clippy | none queued |
| Jira | `Jira` | core | none counted | none queued |
| Claude | `Claude` (today in `pages`) | core | not counted | none queued |
| the clock | `Clock` (today `prw_core::clock`) | core | `Instant::now`, `SystemTime::now` calls, see clippy | app-root |
| session kind | `Kind` (today `core::session::frame`) | core | text matches, see `owners.json` | kind-in-core |
| PR key | `PrKey` | core | 6 functions that take `repo, number` as a pair and use only the number with a repo: `checkouts::clone_fetch_pr`, `reread` (2), `oldguard::tidy`, `ask::request`, `changes::pr` | none queued |
| PR and its state | `PullRequest`, `Pr` (`pr`, `tickets`) | pr | not counted | pull-request-everywhere |
| action | `Action`, with its words in `Word`; the page's `Button`, with its words in `ButtonWord` | core | a finding's mark and the busy question's answer stay text in their `Button` | none queued |
| root | `App` | prw | none: the read of `App::check` is `prw_pr::read` and main's CI is `prw_pr::mainred` | app-root |

Two tests hold the counts and only let them fall: `code.rs` block `code_shape` (loose functions, collection aliases, tuple arguments, per
crate) and `code.rs` block `owners` (crate edges and depth, `.as_str()` matches, `_ =>` arms on our own enums). Clippy bans `Gh::find`,
`Command::new` and the clock reads outside `core` (`crates/clippy.toml`).

How to run the tests and cut a release: [Development](docs/development/README.md).
