# PR Watch in Rust: built beside the old app, switched in one go

The plan of the `rust` lane: `prw` is built beside the old Python app until it does all the old app does, and then
replaces it in one install. It follows DECISIONS "PR Watch's backend is
rebuilt in Rust beside the old app and switched in one go" (2026-10-29, its evening Then), "PR Watch runs on Windows,
Linux and macOS", "The page moves to htmx, card by card", "Sessions run in `prw host` and open in your own terminal
with `prw attach`", "What people see is named PR Watch and PR Watch Session", "PR Watch's public interface is `prw
<word> --json`", "The Rust plan's choices", "A PR's state is kept and owned" (2026-10-28, with its Thens and the
priority of 2026-10-29), "Reuse what time has tested", "PR Watch has a plugin architecture", "Every chat can read
everything the app knows" and "Everything PR Watch writes on the user's Mac has one owner and a lifetime".

The maintainer, 2026-10-29: "historical consistency is not important, what is the fastest way to migrate to the new
devboard and the new rust backend", then "yes to all five and the split".

Where we start (measured 2026-10-29): 68,000 lines of Python in `bin/` (662 files) and 5,000 in `dashboard/`; about
100,000 lines of tests, and 364 of the 374 test files import the Python, so none of them can check `prw`. `prw` has one
word (`libfile`, 589 lines). The Swift app is 1,513 lines; the page is 158 components, about 12,400 lines of JS. The
Rust lane had shipped nothing: its one item parked on "no answer from windows, linux, macos".

## The rules

1. **Beside, not inside.** prw is a program of its own. No Python caller switches to it, no Python fallback, no
   passthrough: no `prw serve` handing an address to Python, no `prw ctl` handing a word to a script. The old app runs
   as today until the switch.
2. **Its own state.** prw keeps its state in its own `pr-watch.db`, empty at its first start. No history is imported: the
   old JSON state, logs and records stay behind; only what you set per PR is copied once at the switch ("The switch"). It reads `config.json` as it is, the settings you keep: the same file,
   the same keys the page saves.
3. **Its spec is DECISIONS and the docs.** The Python is only a reference for what a rule means. No matching of the old
   words, log lines, exit codes or JSON, except the JSON the page reads: the page is unchanged until after the switch,
   so each address keeps the fields the page's code reads ("Tests").
4. **One end-to-end test per item, and one outside test per irreversible act, written first.** Each item writes its
   test from its spec before its code and sees it fail. It runs `prw` as a program with the fake gh (and the fake Jira
   where the item has Jira) and imports no PR Watch code. An item that does an irreversible act also writes that act's
   own test the same way ("Tests"). Unit tests only for the state machine tables and the time math. Nothing else. A
   test that cannot fail first says why in the commit.

   **Then (2026-11-22, DECISIONS "Each type is tested alone: its parts come in through traits, and its test mocks them").** Each type does one job, takes its composed parts through its constructor as traits, and is tested alone with those parts mocked (`mockall` behind `prw-core`'s `mocks` feature). A store or file type's own test uses an in-memory SQLite database or a temp folder; plain data and pure functions stay real. An adapter's own test calls the adapter in `core` against the fakes, with no `prw` process.
5. **It ships on this Mac.** An item ships when `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
   `cargo test` pass on this Mac. Windows and Linux run after each release on main's head, never before a ship; a red system is
   a line in queue.log and a dev board notification, a silent one a line (the runner's `board-window/src/ship/cargo.rs` and
   `board-window/src/cmds/systemsday.rs`). A fix item in this lane waits for the maintainer's word: `QUEUE_FIX_ITEMS` there is off
   ("I wanna see as much progress as possible on mac first", 2026-10-29). No item makes a release; only the switch item
   does (the runner: tools/rust-lane-lean).
6. **No new macOS-only code.** What differs per system sits behind one core adapter, with a stand-in for tests ("What
   differs per system").
7. **Cargo by its path**, `$HOME/.cargo/bin/cargo`, never through PATH.
8. **Python only gets fixes.** Until the switch the old app gets only the fixes you need now. A feature waits for its
   part in Rust: the queued features are folded into these items or wait for the switch.
9. **The page and the Swift app stay.** `prw serve` serves the page's files as they are and the JSON their addresses
   read. One exception: the setup screens and Settings are built in rust-install as HTML and CSS with htmx, at /setup
   and /settings, from minijinja templates: a debug build reads them from their files and the open page reloads by
   itself when one changes, a release packs them into the binary, and their folds are remembered in pr-watch.db, not in
   the browser (DECISIONS "The first run is one screen, two when something blocks", "The pages' templates are
   minijinja's" and "The page's small memory lives in pr-watch.db"); the page itself is not edited until the switch
   points it at them. The other htmx cards and the Tauri window come after the switch.
10. **Every outside write goes through an adapter's write side:** a GitHub write, a git push, a Jira write, a session's
    start, a notification, a file outside prw's state folder.
11. **No script ships.** Shell scripts are not cross-platform, and Windows has no Python by default. What a script did
    is a `prw` command, and a skill that called a script calls the command ("The shell scripts"), the skills' Python
    helpers included. The dev tools' scripts are the next plan's.
12. **prw serve takes its saved port again** after a restart, a Quit or an update: the phone's address (same Wi-Fi, at
    that port) must not change. The htmx pages keep their small memory in pr-watch.db ("The store": `memory`), not in
    the browser's localStorage, so the port no longer protects it. The old page, which stays until its cards move to
    htmx, still keeps its own in localStorage, which the browser files per address, port included (`dashboard/server.py`,
    `bind()`: "a page's theme and storage belong to its port"). App data stays in pr-watch.db.
13. **No plan session and no review session.** Each item names the spec sections it builds, and the build reads the spec
    directly.

## The layout

The plugin architecture's three layers, held by Cargo itself: a crate uses only what its Cargo.toml names, and a
circle does not build.

```
Cargo.toml            the workspace; each crate's version pinned once ([workspace.dependencies])
crates/
  core/               prw-core: the only crate that touches the outside world
    src/clock.rs      now and stamps; PRW_NOW fixes the time for tests
    src/home.rs       the state folder per system; --state-dir
    src/wire.rs       one parser for words and flags; JSON out; exit 0, 1 or 2
    src/log.rs        tracing: one line per event, today's file, the daily archive step
    src/store.rs      pr-watch.db: open, migrate (PRAGMA user_version), one transaction per write
    src/door.rs       the state machine's door, for any table
    src/paths.rs      every path prw writes, with its owner and lifetime
    later             session, github, git, jira, notify, programs, processes, secrets, open
  features/           one crate per plugin, prw-<name>: its tables, words, routes and check steps
  host/               "PR Watch Session": the session host, from prw-core's session module only
  prw/                the top, bin only: main.rs wires the words; serve.rs wires tokio, axum and the owners
  testkit/            the outside tests' kit: the sandbox and the fakes; it depends on no prw crate
```

| Layer | Python today | Rust |
|---|---|---|
| core | `bin/core/`: one module per outside thing, each with a stand-in | `prw-core`: one module per adapter; a trait (the port), the real one, its stand-in |
| features | `bin/<name>/` and its `api.py` | `prw-<name>` and its `api.rs`; the rest is `pub(crate)`, so no one reaches its insides |
| top | the watcher, the server, the app shell | `prw`, one binary: it only wires |

- The crate is `prw-core`, never `core`: that name is Rust's own library.
- The host: `prw_core::host::Host` holds the services (clock, log, store, the adapters). A feature's
  `register(&mut Registry)` adds its words, its routes (an axum Router), its check steps and its settings' defaults.
  The top lists the features.
- The types are the typed contracts: the compiler checks every api, so pyright has no Rust twin.
- `libfile` moves into a feature crate of its own, unchanged.

## Tests

- **One end-to-end test per item** lives in `crates/prw/tests/`. prw is a bin-only package, so it can only run the built
  binary (`CARGO_BIN_EXE_prw`); its one dev-dependency is `testkit`. It is one scenario that walks the item's parts
  through the process, in a sandbox, with the fake gh (and the fake Jira where the item has Jira).
- **The testkit:** a sandbox (a temp state folder, a config.json, a temp HOME) and the fakes, small Rust programs so
  they run on all three systems: a fake gh that answers from a world file and logs each call, a fake claude that plays
  a script (it runs prw's words and fires the hooks), a fake Jira (an HTTP server inside the test), and git remotes as
  temp bare repos. Nothing reaches GitHub, Jira, Claude, the old app or your own settings.
- **One outside test per irreversible act**, on top of the item's end-to-end test (the maintainer, 2026-10-30, quiz:
  "Test each irreversible act (Recommended)"). The acts are the writes of rule 10 that cannot be taken back. Each act has
  its own test in `crates/prw/tests/`, in the item that does it, written first like the rest. It runs `prw` as a program in
  the sandbox, with real git on temp bare remotes and the fake gh and fake Jira logging every write. It checks both
  sides: the act happens once when it is allowed, and when it is refused the outside world stays as it was.

  | Act | The test checks | Item |
  |---|---|---|
  | a git push with a lease | the remote's branch holds the pushed commit; a teammate's commit on the branch first refuses the push and stays the remote's head | rust-pr-actions |
  | a rebase's force push | the same lease; a teammate's push after prw read the head refuses it and leaves the remote as it was | rust-pr-actions |
  | a merge | no merge call while a required check is red or a review asks for changes; one call when approved and green; GitHub's refusal is shown and the PR is not marked merged | rust-pr-actions |
  | a GitHub comment or review post | posted once with its one footer; never an approval or a change request where the rules say comments only | rust-reviews; rust-pr-actions (replies) |
  | a Jira write, a comment or a move | the fake Jira sees only the write asked for; none on `--dry-run`, none from a session outside the guard's table | rust-tickets; rust-chat (Create) |

- **Unit tests** only for the state machine tables (each state is reached, each one but an end has a way out) and the
  time math (limits, intervals, windows). They run on core's stand-ins, in seconds. No other unit tests.
- **The page's reads:** the serve item's test checks, for each address the page reads, the fields the page's code reads
  (a short fields list per address, written from `dashboard/index.html` and `dashboard/ui/*`). No separate browser run.
- Time-based rules use the clock (`PRW_NOW`), never long sleeps. Coverage by `cargo llvm-cov` on this Mac (dev only) is
  measured, with no target.

**Then (2026-11-22, DECISIONS "Each type is tested alone: its parts come in through traits, and its test mocks them").** Each type is tested alone in its crate's test program with its composed parts mocked through `prw-core` and feature traits (`mockall` behind `prw-core`'s `mocks` feature, listed only in `[dev-dependencies]`). Reads are stubbed with no count or order; commands are asserted with their words, once. A store or file type's own test uses an in-memory SQLite database or a temp folder. An irreversible act's adapter test calls the adapter in `core` against the fakes, with no `prw` process; `crates/prw/tests/` keeps only the file scans, the session surface and wiring tests.

## PR Watch's public interface

DECISIONS "PR Watch's public interface is `prw <word> --json`": tools outside PR Watch, the dev tools included, use only
`prw` words with `--json`, never its files. Each answer carries a version, pinned by a test. The words and the items
that add them: `prw tables` and `prw state moves --since` (rust-core), `prw sessions` (rust-sessions), `prw cards`
(rust-serve), `prw errors`, `prw health` and `prw events --follow` (rust-check-loop).

The old app keeps running until the switch, so the dev tools (the flow watch, the errors loop, the away watch) keep
reading it until then and move onto these words in one tools item at the switch.

## Crates

prw uses today: `zip` 2 (deflate only), with flate2, miniz_oxide, crc32fast and zopfli under it. Each crate comes with
the item that needs it.

| Crate | Version | Why | Item |
|---|---|---|---|
| serde, serde_json | 1.0.229, 1.0.154 | JSON in and out | rust-core |
| tracing, tracing-subscriber | 0.1.44, 0.3.23 | spans carry the PR, ticket and session; our formatter writes the line | rust-core |
| rusqlite, bundled | 0.41.1 | pr-watch.db; one SQLite on all three systems; WAL, busy timeout, BEGIN IMMEDIATE | rust-core |
| dirs | 7.0.0 | the home folder per system | rust-core |
| flate2 | the one under zip | the log archive's gzip | rust-core |
| winresource (at build time) | 0.1.34 | each Windows binary's description, "PR Watch" or "PR Watch Session", which Task Manager shows | rust-core |
| tokio, tokio-util | 1.54.1, 0.7.20 | prw serve and prw host: tasks, channels, Semaphore, JoinSet, CancellationToken; Unix sockets and Windows named pipes | rust-sessions |
| portable-pty, vt100, crossterm | 0.9.0, 0.18.1, 0.29.0 | a session's terminal (ConPTY on Windows), its screen copy, raw mode and the window's size | rust-sessions |
| axum | 0.8.9 | the routes | rust-serve |
| which | 8.0.6 | finding gh, git and claude | rust-pr-flow |
| sysinfo | 0.39.6 | is a process alive | rust-sessions |
| keyring | 4.2.0 | the usage read's saved login | rust-settings |
| reqwest, with rustls (new) | pinned at its item | Jira's REST API and the usage read over HTTPS | rust-tickets |
| chrono (new) | pinned at its item | local time: the working hours, a reminder's day | rust-check-loop |
| qrcode (new) | pinned at its item | the phone's QR code | rust-serve |
| sha2 (new) | pinned at its item | an update's SHA-256 | rust-install |
| minijinja (feature `loader`) | 2.24.0 | the HTML of the setup screens and Settings: Jinja templates read at run time, every value escaped in `.html`, an undefined name fails (strict undefined) | rust-install |
| minijinja-autoreload (without `watch-fs`), minijinja-embed | 2.24.0, 2.24.0 | a debug build reads the templates from their files and builds again when one changes; a release packs them into the binary (embed also runs in build.rs) | rust-install |
| notify (`PollWatcher` only) | 8.2.1 | the pages crate reads the templates folder every 300 ms in development; FSEvents dropped events under load |
| tower-livereload | 0.10.3 | in development the open page reloads by itself when a template or a style file changes; a tower layer, as axum's are | rust-install |
| htmx (a vendored file) | 2.0.11, 16.9 KB gzip | those pages swap their parts in and set the page's small memory (a fold's toggle) with their requests; no build step | rust-install |

After the switch: tauri 2.12.5 with its autostart, notification, updater, single-instance, opener and positioner
plugins for the window, and the page's cards on minijinja and htmx, which rust-install brought in. Not taken:
hyper-util (no passthrough any more), tracing-appender ("Logs"), clap (the words take few flags; one hand-written
parser), interprocess (tokio has the sockets and pipes), askama (it compiles the templates into prw, so each HTML
change would need a rebuild and a restart), Vite and TSX (the page
moves to htmx).

**Why 2.24.0 and not 3.0.5.** minijinja's 2.x line is from 2024-04-28 and 2.24.0 (2026-08-12) is its last release, with
minijinja-autoreload and minijinja-embed at the same version. 3.0.0 is from 2026-10-08, has had five patch releases
since, and its autoreload crate is still an alpha; moving to 3 can wait for that crate's stable release.
tower-livereload 0.10.3 (2026-03-01) needs tower 0.5 and http 1, the same as axum 0.8.9.

## The state machine in Rust

Where Rust's tools pay off for this app:

| Tool | For PR Watch | Where |
|---|---|---|
| enums with an exhaustive match | yes, the most value | states, events, outcomes, owners: a new state does not build until every match says what it does (no `_` arm: clippy's `wildcard_enum_match_arm` denied in the tables) |
| a type for what a check may move | yes | `CheckMove::{Merged, Closed}` is all a check can send; every other fact is a field of its picture |
| channels: watch, mpsc, broadcast | yes, inside `prw serve` and `prw host` only | watch: the latest picture of a PR, exactly "no list of past facts"; mpsc: the hooks' events to a PR's task; broadcast: a host's output to its attached terminals, the page's stream |
| one task per PR | yes, in `prw serve` | a worker, never the truth |
| `Arc<Mutex<T>>` | avoid for state | a lock shared by tasks is a second truth beside the db; only for a small cache with no `.await` inside (clippy's `await_holding_lock`) |
| SQLite transactions | required | many processes write: sessions' words, your clicks, the check, hooks, the owners. A channel cannot cross processes; a transaction can |

**The tables.** Each table is a module of its feature: an enum of its states, its rows as data (for the door, the
diagram and `prw tables --json`), and its per-state answers as matches the compiler checks. The tables: a PR, a
ticket's step, a session, a question, a PR's item (finding, comment, handed change, failing check), a review pass. The
states are dev/specs/state-machine.md's; the old tables (bin/tickets/prstates.py, states.py, flowtables.py,
bin/settle/findstates.py, bin/rebase/stackstates.py, bin/reviews/passstates.py, reviewstates.py) are the reference for
the rows.

```rust
pub enum Pr { Draft, InReview, Fixing, WaitsForGitHub, Pushing, Staged, YourCall, Held, BehindMain,
              ConflictsWithMain, CheckFailing, Reworking, Merging, MergeRefused, Merged, Closed }

impl Pr {
    pub fn word(self) -> &'static str { ... }     // "In review": as the page shows it
    pub fn owner(self) -> Owner {                 // no `_` arm
        match self {
            Pr::Draft | Pr::Held | Pr::YourCall => Owner::You,
            Pr::InReview => Owner::Session(Kind::Review),
            Pr::Pushing | Pr::Staged | Pr::BehindMain | Pr::Merging => Owner::App,
            ...
        }
    }
    pub fn limit(self) -> Option<Minutes> { match self { ... } }
    pub fn takes(self, picture: &Picture) -> Option<Pr> { match self { ... } }   // the facts it acts on now
}

pub enum Outcome { Review(ReviewEnd), Fix(FixEnd), Push(PushEnd), Rebase(RebaseEnd), Conflict(ConflictEnd),
                   Check(CheckEnd), Merge(MergeEnd) }
pub fn next(state: Pr, done: &Outcome, picture: &Picture) -> Next { match (state, done) { ... } }
```

A word in the db that no enum knows parks its key with one line, never a panic. One unit test walks every state and
every outcome: each `next()` has its row, each state is reached, each state but an end has a way out.

**The store**, `pr-watch.db` in the state folder. Only prw opens it. WAL, busy timeout 5 s; the schema's version is
SQLite's own `PRAGMA user_version`, one numbered step per item that changes it.

```
states    (tbl, key, state, version, since, by, why, owner_job, parked)   one row per key
moves     (id, tbl, key, frm, to, by, at, why, version, refused)          each key's moves
pictures  (tbl, key, at, facts)                                            the latest picture, replaced
items     (pr, item, kind, state, version, since)                         rust-pr-flow
sessions  (id, kind, key, pr, job, host, claude_id, since, last_event)    rust-sessions
memory    (key, value, at)                                                 the page's small memory, rust-install
```

**The page's small memory** is the table `memory`: which folds are open (Settings' Advanced folds included), the open
tab and unsent chat text, never the browser's localStorage. An htmx request sets a row (a fold's toggle sends one) and
prw renders each fold already open or closed, so the page paints right on load, with no flicker and no script of ours
for it. The phone and the Mac share one memory: a fold opened on one is open on the other.

Each feature adds its own tables (errors, holds, chats, the settings' undo). A key's rows go N days after its end
state ("Keep logs for N days"), in the daily step: a delete.

**The door**: `prw state move | list | moves | forget | pictures | done | job | item`, each one `BEGIN IMMEDIATE`
transaction:

1. read the key's row;
2. the sender read another version: refused as stale, one line;
3. ask the table: the state, the event and the sender give a row or none;
4. no row: the key parks with one line on its row and in state-machine.log; nothing moves, nothing skips ahead;
5. write the state, the version plus one, since, by, why and the owning job; add the move; commit;
6. one line in state-machine.log.

The same event twice changes nothing (a move to the state it is in; a done whose job was taken). Measured: four
processes moving one key 100 times each made 400 moves, none lost, in 0.25 s.

prw refuses every move with no row from its first item: it has no log-only phase.

**The whole picture per check.** One call per check sends every PR's and ticket's picture (merged, closed, comments,
findings, behind main, checks, Jira's status, its subtasks). prw keeps the latest one per key; the state acts now on
what its `takes()` says; when its owner's job ends, `next()` reads the picture as it is then. No list of past facts.
The check sends it, never the page.

**Owners and the priority.** Each state's owner is a match. The row keeps the job that owns it (a session's id, or the
app's job). Only that job's done moves the state; another's done is kept as a fact of the picture. A check sends only
Merged and Closed as moves. Draft, Held and Your call stay yours. When an owner is done and the picture holds several
things to do, the highest wins: (1) merged or closed; (2) a conflict with main; (3) staged fixes, pushed; (4) behind
main, rebased; (5) a failing check, run again, then fixed; (6) findings and teammates' comments, fixed; (7) a head not
reviewed, reviewed; (8) approved and green, merged. A step that runs is never interrupted.

**First sight.** A PR prw sees for the first time gets its first state from its facts, once. A head you reviewed on
GitHub counts as reviewed, and so does your own PR's head at prw's first check: an empty db starts no burst of reviews.

## The long-running prw: tokio where it fits

The one-shot words stay synchronous: `prw state move` starts no runtime, and a prw start costs about 6 ms (measured
2026-10-29), so the guard and the session words are one-shot processes. tokio runs in the two long-running kinds of
prw: `prw serve` (the page, the check loop, the owners) and `prw host`, one per session.

- **One task per open PR**, rebuilt from pr-watch.db when prw serve starts:

```rust
loop {
    select! {
        _ = stop.cancelled() => break,                                       // Stop, Quit, an update
        Ok(()) = picture.changed() => door.picture(&key, &picture.borrow()), // the latest picture only
        Some(event) = session.recv() => door.session(&key, event),           // its hooks: step ended, waits, closed
        _ = sleep_until(limit) => door.time_limit(&key),
    }
    // the door names the owner now; the task starts it once
}
```

- A tokio `Semaphore` caps the live sessions: one permit each, given back when its host ends (a setting, 4 by
  default). The tasks live in a `JoinSet` under a `CancellationToken`: Stop and Quit end them cleanly.
- The db stays the truth: a one-shot prw still moves keys (a session's word, a click); the task reads the row again
  before it acts. prw serve sees another process's write by SQLite's `PRAGMA data_version`, read twice a second. A
  crash or a restart of prw serve loses nothing and ends no session: the hosts are their own processes.
- In prw serve one thread owns the writing connection and takes its requests over a channel; readers use their own
  connections (WAL lets them read while it writes).
- One failing request or task must not stop the rest: the release profile unwinds on a panic (it aborts today,
  Cargo.toml), and a task's panic is one record in Errors.

## Sessions

DECISIONS "Sessions run in `prw host` ...". prw never uses tmux; tmux goes with the old app at the switch.

1. `prw host <id>` starts one small process per session, "PR Watch Session" in Task Manager and Activity Monitor
   (`pr-watch-session` on Linux). It holds the session's hidden terminal (portable-pty: ConPTY on Windows, a
   pseudo-terminal on macOS and Linux), runs claude in it, and keeps a copy of its screen (vt100). It is started
   detached, not as prw serve's child, so it runs with no window open and through PR Watch's updates (the dtach and
   abduco model: attach and detach only).
2. One local socket per session in the state folder: a Unix socket on macOS and Linux, in a folder only you can open;
   a named pipe on Windows, with a security descriptor for your user only. Over it go attach, detach, keys, the
   window's size, a message (`prw send`) and the screen (`prw screen`). Each side says its protocol version first; a
   host from an older version can still be watched.
3. `prw attach <id>` puts your terminal in raw mode (crossterm) and relays keys, output and the window's size. On
   attach the host sends its screen copy, then the live output, so the screen shows at once, also mid-output.
   Closing the window detaches; the session goes on. `prw sessions` lists them: id, job, ticket, PR, since, attached
   or not.
4. Until the page moves to htmx, its own terminal stays: prw serve relays the host to it (POST /api/terminal/open,
   input, resize, close), keys included, as the page asks today. After the switch: Open terminal runs Settings ›
   Terminal's command with `prw attach <id>`, and the page only watches (its screen as HTML every 2 s, look A of
   ~/.pr-watch-dev/mockups/session-view/).
5. Claude Code's hooks report to prw: Stop (the step ended), Notification (it waits for an approval or for input),
   SessionEnd (it closed), and the PreToolUse guard. Each runs `prw event <session> <kind>` or `prw guard`. A state's
   time limit catches a session that stalls; known dialogs are turned off at the launch.
6. A session ends when its job is done (its memory freed) and comes back with its memory (`claude --resume <id>`)
   when you open it or a new event needs it. One Claude process per session, always.

The host is a small binary of its own: Windows shows each file's own description, so it needs its own file anyway; it
stays small (a terminal, a socket, vt100), so a session starts fast; on Windows a running .exe cannot be overwritten,
so each version's host runs from its own copy in the state folder (`hosts/<version>/`) and an update never waits for a
session. Its protocol version lives in prw-core, so `prw attach` and the host stay in step. Linux keeps 15 characters
of a process's short name, so `top` shows `pr-watch-sessio`; `ps -f` shows it whole.

## What differs per system

| What | Core adapter | macOS | Windows | Linux | Tested crate or plugin |
|---|---|---|---|---|---|
| a session's terminal | session | pseudo-terminal | ConPTY | pseudo-terminal | portable-pty; vt100 keeps the screen |
| a session's socket | session | Unix socket | named pipe, your user only | Unix socket | tokio's own; windows-sys for the pipe's owner |
| your terminal in raw mode, its size | attach | | | | crossterm |
| the state folder | home | ~/.pr-watch | %USERPROFILE%\.pr-watch | ~/.pr-watch | dirs |
| finding gh, git, claude | programs | PATH, Homebrew's places | PATH, .exe and .cmd | PATH | which |
| installing a missing tool (the first run's fix button) | programs | brew | winget | the distro's package manager | none: the system's own tool runs; a fake brew in tests |
| is a process alive | processes | the process list | the process list | the process list | sysinfo |
| saved secrets (the usage read) | secrets | Keychain | Credential Manager | Secret Service | keyring |
| local time | clock | the system's zone | the system's zone | the system's zone | chrono |
| notifications | notify | the Swift app's `--notify` until Tauri | a stand-in until Tauri | a stand-in until Tauri | tauri-plugin-notification after the switch |
| opening a link or a folder | open | open | start | xdg-open | tauri-plugin-opener after the switch |
| the updater | updates | the app swapped from the release | after the switch (Tauri) | after the switch (Tauri) | tauri-plugin-updater after the switch |
| start at login | the window | the Swift app's login item | after the switch | after the switch | tauri-plugin-autostart after the switch |

Each adapter has its stand-in, and every item's tests run on all three systems after each release.

A message to a Claude session has no adapter. Claude Code carries it over a Unix socket on macOS and Linux, WSL 2
included, and over a named pipe on native Windows. PR Watch's messenger only uses Claude Code's `SendMessage`
(`crates/features/sessions/src/messenger.rs`). A session inside WSL 2 cannot reach a native Windows session, so PR
Watch runs on the same side as its sessions. The Windows work starts with two steps on the Windows PC:

- Check that the messenger reaches a session's named pipe. It sends to `uds:` and the path in `messagingSocketPath`.
  The session's `/status` shows its own address in the Peer address row.
- Move `Computer::alive` (`crates/types/src/computer.rs`) to the sysinfo row above. Today it answers true for every
  pid on Windows.

Source: Claude Code's page on cross-session messaging, read 2026-12-08.

## Logs

- One line per event, `<YYYY-MM-DDTHH:MM:SSZ> <one line, at most 1000 characters>`, through tracing. Spans carry the
  PR, ticket, session and job; the words are prw's own ("pr orders#167: Pushing → In review by app v8"), matched to no
  old line.
- The writer opens the file for each line, in append mode: it follows the daily step's rename on all three systems,
  and one line is one write, so the lines of many processes never mix.
- Logs hold only today: once a day each moves to `archive/<name>-YYYY-MM-DD.log.gz`, and the days past "Keep logs for
  N days" (7 by default) go. A session's own logs go with its folder N days after it ended.
- Machines read rows, not lines: the moves are rows (`prw state moves --since <day> --json`). A log stays text for
  people.
- tracing-appender is not taken: its daily file has the date in the live file's name, rolls at UTC midnight inside
  each process, keeps old files by count, never compresses, and its background writer loses the lines still queued
  when a build aborts on a panic.

- `logs/spans.log` holds the measures: one line per GitHub or Jira call, check round, session start and end, queue step
  and slow window frame, `<stamp> <one JSON object>` such as `{"ms":412.3,"ok":true,"span":"github.call","what":"api
  pulls"}`. Its writer is `Spans` in `crates/core/src/spans.rs`, a tracing layer for the target `spans` that writes
  through the same one-line writer and rotates like every log. A span over its budget (`crates/core/src/budget.rs`)
  sends one quiet Errors warning an hour. Nothing leaves the Mac (2026-12-09).

## The switch

No run beside the old app comes first. The switch happens when the Rust items are done and their tests pass on this Mac;
what breaks after it is fixed forward (DECISIONS dd9afdcb1).

**The controls list comes first** (the maintainer, 2026-10-30, quiz: "Controls list before switch (Recommended)"). The
board's move to the egui window (25eb5cbb0) silently lost the usage number boxes, found by chance. The page must not
lose a control the same way. Before anything below, one agent pass reads today's page card by card and lists every
control: each button, switch, input, menu and link, from `dashboard/` and its routes, with the address or action word it
sends. It checks each one in prw: the route answers, the fields it reads and writes are there, and a test covers it. The
old Settings dialog's and setup screen's controls are checked against /settings and /setup. A missing control becomes a
line in rust-switch's checklist and is built before the switch. It is a list read against the code, not a run beside the
old app.

One release (the only one of the lane), cut on the maintainer's word, at a quiet time: no ticket session working (the
old Update dialog waits for the running jobs).

1. **The Swift app** (app/PRWatch.swift) starts prw instead of Python:
   - `startServer` (:236) runs `<home>/bin/prw serve`, not `/usr/bin/python3 <home>/dashboard/server.py` (:239-241).
     It reads the same first line, `http://127.0.0.1:<port>/?t=<token>` (:262).
   - `stopEverything` (:466) runs `prw quit` and `reopenWatcher` (:503) `prw reopen`, not `bin/pr-watch-ctl.sh
     quit|reopen` (:474, :506).
   - `report` (:947) runs `prw report`, not `/usr/bin/python3 bin/prwatch.py report` (:953).
   - `toolsInstalled` (:196) no longer asks for /usr/bin/python3 and the Command Line Tools.
   - The rest stays: /api/summary and /api/stream for the menu bar, `--notify`, the relaunch after a swap.
   - bin/build-app.sh puts prw and the host in the app (both CPUs, signed ad hoc) and no Python or shell script.
2. **The install**, `prw install --switch`, run once by prw serve's first start:
   - the LaunchAgent `local.pr-watch` is booted out and its plist removed from ~/Library/LaunchAgents/. It ran
     `/usr/bin/python3 <repo>/bin/pr-watchd.py` every check interval (launchd/pr-watch.plist.template); prw serve,
     started by the app, runs the checks itself;
   - the old app's tmux server and its sessions end, once none of them works;
   - the skills: skills-prw/ (rust-install) becomes the installed skills, merged with your edits as an update does;
   - Claude Code's settings: the SessionStart hook (session_list) and the permission rules name prw's words;
   - a fresh pr-watch.db in ~/.pr-watch that takes in what you set per PR, once (below), and no history. It records the release
     version that ran the switch. The old app's files stay where they are, and the first update after the switch
     deletes them ("The old app's files", below).
3. **The page** opens the new screens. Its ⚙ Settings button, its links to #settings, Re-run setup, My tickets' Connect
   Jira and the tour's Settings chapter open /settings and /setup (rust-install) at the same section; the old Settings
   dialog's parts and dashboard/setup.html go (the parts other tabs share stay), and the tour's Settings stops follow
   the new Settings' parts. Until now dashboard/ was not edited: the old app read it.
4. **First sight** (above): no burst of reviews. Your open PRs' heads count as reviewed: prw starts with its db (no history) and
   does not review them again, and you review one by hand if you want it. A ticket with no PR whose session ran in the
   old app starts again from Start.
5. **The dev tools** move onto prw's public words in one tools item, queued at the switch (the mac wait and the flow watch: item mac-wait-and-flow-watch-read-prw).
6. **Back out:** going back to the previous release works until the first update after the switch. Its Install writes
   its LaunchAgent again, and its old state is where prw left it. That update deletes the old files, so after it there
   is nothing to go back to.

**What you set per PR carries over** (the maintainer, 2026-10-30, quiz "Carry them over"). `prw install --switch` copies it once from the
old state into pr-watch.db: wait marks (waits.json, after.json), each PR's Auto-fix (autofix.json) and Auto-push (fixpush.json),
and final marks on findings (settle.json). Only history starts empty. Not carried: branchhold.json (a lock, lapses in 60
minutes), claimwait.json (a 10-minute timer), macwait/ and machold/ (marks of sessions waiting for the Mac). Tests: a held PR
stays held and does not merge; a PR with Auto-push off is not pushed; a final mark stays final. Owner: rust-switch;
rust-old-files deletes the files only after. prw reads presets, looks, the phone setting and Your instructions in place
(presets.json, ui.json, config.json's phone_access with phone.json, instructions/), and keeps the clones at
`<state folder>/checkouts/<repo>`.

**The old app's files** (the maintainer, 2026-10-30, quiz "a new update with no perceivable change": "At the next
update" and "Start empty"). The switch release deletes none of them, so going back works. The first update after it
deletes them, once. It runs on the first start of a prw newer than the one that did the switch. So it works whichever
release first carries the code. The switch release's notes say that older history stays in the old app's logs until
then. The item rust-old-files (rust lane, after rust-switch) holds the full list: 93 names with the code that wrote
each, and the rules below. By kind:

| Kind | Names | Fate |
|---|---|---|
| logs and their archives (`actions.log`, `errors.log`, `archive/` ...) | 11 | deleted |
| program output (`dashboard.out`, `pr-watchd.out`, `watcher-stuck-*.txt`) | 3 | deleted |
| JSON state files (`talk.json`, `waits.json` ...) | 38 | deleted |
| record folders (`states/`, `review/`, `background/`, `chats/`, `app-old/` ...) | 31 | deleted |
| marks and locks (`*.lock`, `.pr-watchd.*` ...) | 10 | deleted |
| ticket and pass worktrees (`checkouts/.dev/`, `.passes/`, `.private/`) | | deleted when they hold no work |
| old copies of Claude's settings (`backups/`) | | deleted when older than the switch |
| the LaunchAgent, the old tmux server, the old hook and rules in Claude's settings | | gone at the switch; again if a back-out brought them back |
| the skills' `.sh` and `.py` helpers | | the switch's merge removes those you did not edit |
| `config.json` and its `.bak`, `pr-watch.db`, `logs/`, `hosts/` | | stay |
| your skills and their edits, instructions, presets, looks, phone setting, exports, support bundles, the clones in `checkouts/`, the Jira token | | stay |

## The shell scripts

The maintainer, 2026-10-30: shell scripts are not cross-platform, so no script ships with the app. What each one did
becomes a `prw` command, built in the item that owns its work; a skill that called a script calls the command. The
scripts of the dev tools (dev/, the runner's, setup, sonar, the tests', the docs' and the plugin's checks, and
bin/build-app.sh and bin/release.sh, which ship today only because bin/ is copied whole) are not in this plan: they move
in a plan of their own, right after the switch.

| Script | Item | Replaced by |
|---|---|---|
| install.sh | rust-install | `prw install` with `--check`, `--dry-run`, `--skills` (and `--force`), `--ticket-workflow`, `--ticket-board`, `--no-ticket-board`, `--session-list`; `--setup` is `prw setup`, `--rules` is `prw rules` (rust-settings), `--jira` is `prw jira login` (rust-tickets); `--no-app` and `--no-wait` go with the LaunchAgent and the Desktop app they controlled |
| uninstall.sh | rust-install | `prw uninstall` with `--keep`, `--dry-run`, `--leave-app` |
| Install PR Watch.command | rust-install | `prw setup`; the app opens the setup itself at its first start |
| bin/pr-watch-ctl.sh | the item of each word, below | `prw <word>` |
| bin/session-start.sh | rust-sessions | `prw session-start` (with `--watched-only`) |
| bin/watch-events.sh | none | goes: prw starts every review session itself, in a host, so no session you open follows the events |
| skills/*/config.sh (three copies) | rust-settings | `prw config <key>` and `prw config services` |
| skills/check-reference/refs.sh | rust-settings | `prw read refs <word>` |
| skills/jira-ticket/jira-fetch.sh, jira-root.sh, jira-sync.sh, jira-desc-rest.sh | rust-tickets | `prw jira fetch`, `prw jira root`, `prw jira sync`, `prw jira text` |

The skills' Python helpers go the same way (the maintainer's "no python", and Windows has no Python by default). None
takes a site any more: it is config.json's jira_site.

| Python helper | Item | Replaced by |
|---|---|---|
| skills/jira-ticket/jira-comment.py | rust-tickets | `prw jira comment <KEY> <file> [--update <id>] [--reply-to <id>] [--dry-run]` |
| skills/jira-ticket/jira-create.py | rust-tickets | `prw jira create <body.md> --project <P> --type <T> --like <KEY> [--parent <KEY>] [--relates <K1,K2>] [--dry-run]` |
| skills/jira-ticket/jira-description.py | rust-tickets | `prw jira description <KEY> get <file>` and `prw jira description <KEY> put <file> [--dry-run]` |
| skills/jira-ticket/jira-transition.py | rust-tickets | `prw jira transition <KEY> [<id>]` |
| skills/jira-ticket/jira-changes.py | rust-tickets | `prw jira changes [--mark] <KEY>...` |
| skills/jira-ticket/jira-attachments.py | rust-tickets | `prw jira attachments <KEY> <dir>` |
| skills/jira-ticket/jira-render.py | rust-tickets | `prw jira render <file.xml> [--comments] [--no-desc]` |
| skills/writing-std/check.py | rust-install | `prw writing check <file>...` |

writing-std's reference fetcher (skills/writing-std/references/fetch.py, html2md.py, readers.py, sources.py and
web.py, about 700 lines that turn the standards' pages into Markdown) is not in this table. Only the maintainer runs
it, so it is a dev tool: it moves with the dev tools, in the plan of their own (the parked item devtools-rust).

The guard keeps the old rule (bin/guard/jira.py): a session writes to Jira only with `prw jira comment` and `prw jira
transition <KEY> <id>`, a plan or build session, on its ticket's family; `create`, `description put`, `sync` and
`changes --mark` are refused to every session. docs/development/draw-ticket-states.py is a doc script of the dev side:
the next plan's.

`pr-watch-ctl.sh`'s words, by item. Each keeps its name as a `prw` word unless said.

| Item | Words |
|---|---|
| rust-core | paths; states (now `prw tables`) |
| rust-check-loop | status, run, shutdown, power-on, quit, reopen; errors, errors-ack, health, report; events and log (now `prw logs open events` and `prw logs open actions`) |
| rust-pr-actions | fixes-staged, reply, comment, change, change-done, post-replies, net-failed, claim, unclaim, ack, not-mine, open, now; wait, unwait; check-staged, check-call; conflicts-solved, conflicts-call |
| rust-reviews | review-now, review-stop, queue-order, review-mine |
| rust-sessions | mac-waits |
| rust-tickets | step, ask, unask, question, decided, repo, claim-ticket, unclaim-ticket |
| rust-chat | chat, ticket-draft, ticket-needed, ticket-needed-done; code, board, prs, pr-checks (now `prw read ...`) |
| rust-settings | the switch words (auto-review-on and off, auto-review-hours, auto-rebase, auto-fix, auto-push, auto-merge, mine-review, ticket-plan, ticket-build, ticket-full, notify-on, notify-off, notify-test, switches); refs (now `prw read refs`) |

## The order of the items

Twelve items, riskiest and most valuable first. Each is one area that a single build can finish, and its text names the
spec sections it builds, so the build reads the spec directly. Sizes are S, M or L; an L is built in one go if it fits,
and the planner may still split it. Each lands on this Mac's cargo checks and makes no release; the switch does. Once
queued, an item's text is dev/queue/items/<id>.md; its "Folds:" line names the queued items it replaces (the parked
state machine and rust-* items among them).

| # | Item | Size | Needs | Why here |
|---|---|---|---|---|
| 1 | rust-core: the layered workspace, prw-core, the testkit; the state tables and the door in pr-watch.db; refused parks | L | | everything builds on it and writes through the door: the riskiest change first |
| 2 | rust-pr-flow: one check's read from GitHub; a PR's state kept and owned, done picks the next by the priority; a PR's items as rows | L | 1 | why we move: orders#167, orders#170, PRJ-1664 |
| 3 | rust-serve: the unchanged page, its token, stream and phone listener; the cards from the kept states | L | 1, 2 | every route lives behind it; you can look at prw from here on |
| 4 | rust-sessions: prw host, prw attach, prw sessions; the guard; sessions by job; hooks, done, resume, the page's terminal; `prw session-start` | L | 1, 2, 3 | the one way to run a session on all three systems |
| 5 | rust-check-loop: the loop in prw serve, its events and notifications; Errors, Health, Activity, Logs | L | 3, 4 | the LaunchAgent can go |
| 6 | rust-pr-actions: the git adapter and Pushing; Auto-fix; Behind main, Rebase now, conflicts; reviewers, checks, Auto-merge | L | 2, 4 | GitHub writes; the job orders#167 lost; the most used session |
| 7 | rust-reviews: when passes start and the queue; the review session's words; the private review | L | 2, 3, 4, 5 | the most sessions at once |
| 8 | rust-tickets: Jira's adapter, My tickets' reads and moves; a ticket's step kept; Start, plan and build sessions; `prw jira`, the skill's scripts included | L | 2, 4, 5 | PRJ-1664 |
| 9 | rust-chat: the chat part and its read list; the Ticket chat; the New ticket chat | L | 8 | |
| 10 | rust-settings: config.json, Undo, presets, rules, switches, refs, `prw config`; Usage | L | 3, 6, 7 | |
| 11 | rust-install: the lighter first run; Settings' folds; `prw install`, Uninstall; updates; the shipped skills in prw's words, `prw writing` | L | 4, 6, 7, 8, 9, 10 | the switch's install; after the switch prw brings its own next release |
| 12 | rust-switch: the controls list of today's page, then one install makes prw the app | L | 4, 5, 6, 7, 9, 10, 11 | the switch itself; every push of the lane that changes a shipped file is released at once (since 2026-11-06) |

## After the switch

- The page moves to htmx card by card (the setup screens and Settings came first, in rust-install): each route returns
  its card's HTML (minijinja, from the same enums and state), the page swaps it in, and its Preact part goes in the same
  item. The session's screen in the page (look A) is the first of these cards. xterm.js and the page's terminal go;
  Open terminal runs Settings › Terminal's command with `prw attach`. The page's small memory (folded bands, the open
  tab, unsent chat text) goes to pr-watch.db with them ("The store": `memory`), so the page has no localStorage.
- The Tauri window replaces the Swift app; three installers per release from one matrix workflow; Tauri's updater
  replaces the app swap. Then Windows and Linux work end to end.
- The old app's files in ~/.pr-watch go at the first update after the switch: the item rust-old-files, in the rust lane
  after rust-switch ("The switch").
- The Python goes: bin/, dashboard/*.py, the Python tests. The shell scripts the app shipped go with it ("The shell
  scripts").
- The dev tools read only prw's public words. Their own scripts move to Rust in a plan of their own, right after the
  switch.
- The features that waited for the switch (the sort of 2026-10-29), each built on prw.

## Decided

The maintainer, 2026-10-29 evening, "yes to all five and the split" (DECISIONS a935071cc):

1. A Rust item ships when cargo fmt, clippy and its tests pass on this Mac; Windows and Linux run after each release on main's
   head, a red system becomes a fix item. (Later that night, "I wanna see as much progress as possible on mac first": a
   red system is a line in queue.log and a dev board notification for now; the fix item waits behind `QUEUE_FIX_ITEMS`.)
2. Python gets only the fixes you need now; a feature waits for its part in Rust.
3. prw is built beside the old app: no Python caller switches to it, no fallback, no matching of the old words, log
   lines, exit codes or JSON beyond what the page reads; its own empty pr-watch.db, nothing imported.
4. The switch is one step.
5. The page and the Swift app stay; prw serve serves them; htmx and Tauri come after the switch.

Still true from "The Rust plan's choices" (2026-10-29, "all your picks"): only prw opens pr-watch.db; logs through
tracing, not tracing-appender; Windows and Linux on the private github.com copy (the Windows PC as its self-hosted
runner, Linux in Docker on this Mac); macOS installers at every release, Windows and Linux after each release and on the maintainer's word;
the dev tools stay on this Mac (WSL2 when the maintainer builds from Windows); the weight budget raised for htmx (from
rust-install, the first htmx pages); live sessions capped by a setting, 4 by default; the state folder `%USERPROFILE%\.pr-watch` on Windows,
`~/.pr-watch` on macOS and Linux.

Changed by the evening's choice:
- Step 4 part 0 as two items (0a, 0b): now one item, rust-core.
- prw required from the first piece: now prw is the app from the switch on; before it, nothing needs it.
- The bugs lane's four table items before the first piece: no longer; their rules are in these items, and
  session-owner-one-record is in rust-sessions.
- A Windows and Linux preview after piece 35: no longer; a live run there comes after the switch.
- The door's log-only phase and its 3 clean days: prw refuses from its first item.

The maintainer, 2026-10-30:

- **Crates:** "looks good on crates". reqwest with rustls (Jira and the usage read over HTTPS), chrono (local time for the
  working hours and a reminder's day), qrcode (the phone's QR code) and sha2 (an update's SHA-256). chrono and not jiff:
  it is the long-time standard (928 M downloads) and the builders know it best; jiff is younger (0.2).
- **First sight:** "ok, I can manually review if needed". At the switch your open PRs' heads count as reviewed: prw
  starts with its empty db and does not review them again.
- **Setup's Import is not ported:** "drop import". At a first setup the old app copies the config.json of another copy
  that runs from a git checkout on the same Mac (dashboard/server.py `setup_import`, `prwatch.other_install`). prw reads
  the same config.json in the same folder, so there is nothing to copy.
- **No shell script, no Python, no JavaScript or TypeScript but the UI:** "no JS/typescript except UI, no python, just
  rust for backend, btw shell scripts are not cross-platform, gotta use rust there I think as well", then, to the quiz,
  "App first, then dev tools". Every shell script that ships with the app is a `prw` command in the item that owns its
  work ("The shell scripts"), the skills' Python helpers too; the dev tools' scripts move in a plan of their own, right
  after the switch.
- **Twelve items, quick and painless:** "No plan or review sessions", "One end-to-end test each", "No releases, bigger
  items", and "make it quick and painless like ripping off a bandaid". The first plan's 31 items are merged into twelve
  along their order and Needs; each names the spec sections it builds; its test is one end-to-end test of `prw` with the
  fake gh (and the fake Jira where it applies), plus unit tests only for the state machine tables and the time math; only
  the switch cuts a release (the runner: tools/rust-lane-lean).
- **The first run and Settings:** "Rust setup item". Today's 5-step setup is never ported. The first run is one screen,
  two when something blocks (what is missing, with its fix; GitHub's sign-in by a device code), then your repos ticked
  from your PRs and reviews of the last 90 days, the Automatic review switch, Start watching, and an end that links to
  Settings for Jira, Usage, Claude Code and Updates. Settings keeps its 14 sections with 38 settings shown first and the
  rest under each section's Advanced; the Jira token and work email move into Settings › Jira, and the skills, the
  waiting-PRs hook and the ticket board into Settings › Claude Code. Built in rust-install as HTML and CSS with htmx,
  from the pictures in ~/.pr-watch-dev/mockups/setup-lighter (branch mockup/setup-lighter, ce87e96c4); no new mockups. Its two old
  bugs (the setup's Extras saying "change later in Settings" about things that are not there, and My tickets' Connect
  Jira landing where there is no token field) wait for it, with no fix in Python.
- **Templates are minijinja's, not askama's:** quiz, "minijinja (Recommended)", to keep hot reloading ("with hot
  reloading, its changes are made live on the real page"). askama compiles its templates into prw, so each HTML change
  would need a rebuild and a restart; minijinja reads them at run time, like Thymeleaf. A debug build reads the template
  files and the open page reloads by itself when one changes (minijinja-autoreload, tower-livereload); a release packs
  them into the binary (minijinja-embed). Undefined names fail, so the end-to-end test that renders every page catches a
  typo. Built in rust-install; the crates are in "Crates".
- **The reference fetcher is a dev tool:** writing-std's references/fetch.py and its four helpers are run only by the
  maintainer, so they move with the dev tools (devtools-rust), not into prw. `prw writing check` stays in rust-install.
- **The page's small memory is in pr-watch.db, not in the browser:** quiz, "In pr-watch.db (Recommended)". Folded
  sections (Settings' Advanced folds included), the open tab and unsent chat text are rows of one small table,
  `memory`; htmx requests set them and prw renders a section already folded, so the page needs no script of ours for it
  and does not flicker on load. Known trade-off: the phone and the Mac share the same folds. Rule 12 keeps the saved
  port, now for the phone's address (same Wi-Fi, at that port) and no longer for localStorage. Built in
  rust-install ("The store").
- **Two cheap safety nets:** quiz, "Which cheap safety nets go into the Rust plan?": "Test each irreversible act
  (Recommended)" and "Controls list before switch (Recommended)". Each irreversible act (a git push with a lease, a
  rebase's force push, a merge, a GitHub comment or review post, a Jira write) has its own outside test on top of the
  item's end-to-end test ("Tests"). One agent pass lists every control of today's page, card by card, and checks each one
  in prw before the switch ("The switch"). Skipped, "Skip it": the switch with the writes off and one turned on per day,
  and the smaller version, three switches off for one day. The maintainer: "the one switch per day on is going to impact
  my work, if the auto-review is off or something, do I have to do it manually? how many swithces and how many days?"
- **The old app's files and prw's history:** quiz "a new update with no perceivable change": "At the next update" and
  "Start empty". The switch release leaves the old app's files where they are, so going back to the previous release
  works. The first update after the switch deletes them (rust-old-files). prw's history starts empty: a fresh
  pr-watch.db, nothing imported from the old JSON state. The switch release's What's new says that older history stays
  in the old app's logs until that update ("The switch"; DECISIONS "The old app's files stay until the first update
  after the switch, and prw's history starts empty").
