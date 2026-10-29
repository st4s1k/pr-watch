# PR Watch in Rust, one piece at a time

The plan of the `rust` lane: how the Python backend moves into `prw` piece by piece, and how PR Watch then runs on
Windows, Linux and macOS. It follows DECISIONS "PR Watch moves to Rust one piece at a time", "Reuse what time has
tested", "PR Watch runs on Windows, Linux and macOS", "The page moves to htmx, card by card", "Sessions run in
`prw host` and open in your own terminal with `prw attach`", "What people see is named PR Watch and PR Watch
Session", "PR Watch is free and open source; its installers are not signed with paid certificates" (all
2026-10-29), "A PR's state is kept and owned" (2026-10-28, with its four "all yes" answers), "PR Watch's commands in
Rust are subcommands of one binary, `prw`", "PR Watch has a plugin architecture" and "Everything PR Watch writes on
the user's Mac has one owner and a lifetime". The questions for the maintainer are at the end, each with my pick
first.

Where we start (measured 2026-10-29): 68,000 lines of Python in `bin/` (662 files) and about 100,000 lines of tests;
364 of the 374 test files import the Python code, only 10 drive a command or an address. The app's Python uses only
the standard library, on Apple's Python 3.9.6. `prw` has one subcommand (`libfile`, 589 lines, crate `zip`). The Swift
app is 1,513 lines; the page is 158 components, about 12,400 lines of JS.

## The rules of the move

1. One piece per item: one `pr-watch-ctl.sh` word (or the words that share one script), one dashboard address with
   its card, one step of the check, one part of the state machine. It becomes a `prw` subcommand or a `prw serve`
   route.
2. The outside test comes first. It drives the piece as you or a session do (the command, the address, the card as
   shown) and imports no PR Watch code. It passes on the Python first, then on the Rust. A route that becomes an htmx
   card is tested on the card as shown (its words and controls in headless Chrome, on the gallery's states), so it
   passes on the Preact part first and on the htmx card after.
3. In the same item the Python caller switches to prw, and the piece's Python goes (for a card, its Preact part too).
   The app works after every item.
4. Every Rust piece builds and passes its tests on Windows, Linux and macOS. No new macOS-only code: what differs per
   system sits behind one core adapter ("What differs per system").
5. A piece's spec is its DECISIONS entries and docs; the Python is the reference where they say nothing. Same words,
   same log lines, same exit codes, same JSON for programs.
6. Fixes users need now stay in Python while their piece is Python. An item of another lane that changes a piece
   already in Rust moves to this lane.
7. Rust never runs a Python script, with two exceptions that shrink to nothing: `prw serve` passes an address it does
   not have to the Python server, and `prw ctl` passes a word it does not have to its Python script.
8. Cargo by its path (`$HOME/.cargo/bin/cargo`), never through PATH. Before an item ships: `cargo fmt --check`,
   `cargo clippy --all-targets -- -D warnings`, `cargo test` on all three systems, and the Python tests of the callers
   it switched (`tests/run.sh --changed`). The Rust runner holds the ship on fmt, clippy and test of the commit
   (`runner/ts/cargo.ts`: one fix session, then parked); the three systems:
   `runner/ts/systems.ts`, `.github/workflows/rust.yml`.
9. prw is required from the first piece. Today it is not: install.sh:130-131 "Never fails the install" without it,
   and an update of a checkout never refreshes it (bin/reapply.py:21). From piece 1, install fails without prw and an
   update rebuilds or downloads it with the code.

## The Rust layout

The plugin architecture's three layers, held by Cargo itself: a crate uses only what its Cargo.toml names, and a
circle does not build.

```
rust/
  Cargo.toml          the workspace; each crate's version pinned once ([workspace.dependencies])
  core/               prw-core: the only crate that touches the outside world
    src/clock.rs      now and stamps; PR_WATCH_NOW and PR_WATCH_AWAKE as bin/core/clock.py reads them
    src/home.rs       the state folder: given by the caller during the move
    src/log.rs        tracing, writing the line log_action writes
    src/store.rs      pr-watch.db: open, migrate, one transaction per write
    src/files.rs      a JSON state file read and written whole under <path>.lock, the lock bin/core/files.py takes
    src/wire.rs       JSON in on stdin, JSON out on stdout, exit 0, 1 or 2
    src/door.rs       the state machine's door, for any table
    src/fakes.rs      the stand-ins (feature "fakes"), for every crate's tests
    later             session (prw host and attach), github, git, jira, programs, processes, watch, secrets
  features/
    tickets/          prw-tickets: the pr, step, session, question and jira tables; the picture rules
    settle/ rebase/ reviews/      their tables; one crate per plugin as its pieces move
  prw/                the top: main.rs wires the subcommands; serve.rs wires tokio, axum and the owners
  window/             the Tauri app (piece 29): the window, the tray, prw as its sidecar
```

| Layer | Python today | Rust |
|---|---|---|
| core | `bin/core/`: one module per outside thing, each with a stand-in | `prw-core`: one module per adapter; a trait (the port), the real one, its stand-in in `fakes` |
| features | `bin/<name>/` and its `api.py` | `prw-<name>` and its `api.rs`; the rest is `pub(crate)`, so no one reaches its insides |
| top | the watcher, the server, the app shell | `prw` (one binary) and `window` (Tauri): they only wire |

- The crate is `prw-core`, never `core`: that name is Rust's own library.
- The host: `prw_core::host::Host` holds the services (clock, log, store, the adapters). A feature's
  `register(&mut Registry)` adds its subcommands, its routes (an axum Router), its check steps and its settings'
  defaults. The top lists the features, as prwatch.py's `FEATURES` does.
- One test reads `cargo metadata` and fails a dependency that goes up, an add-on deeper than two levels or a circle
  (tests/test_layers.py's rules, for Rust).
- The types are the typed contracts: the compiler checks every api, so pyright has no Rust twin.
- Tests: unit tests in each crate run on core's stand-ins, in seconds; each crate's `tests/*.rs` run the built prw as
  a process in a temporary state folder (`std::process::Command`, no crate). Coverage by `cargo llvm-cov` on this Mac
  (dev only, never shipped), no cap, aiming at 100 %.

## How Python calls prw during the move

One adapter, `bin/core/prw.py`, is the only Python that runs prw:

```
bin/prw <words> --state-dir <dir>       JSON on stdin, or nothing
exit 0   the answer, JSON on stdout
exit 1   refused: {"line": "<one line for the card or the session>", ...}
exit 2   usage or broken: one line on stderr
```

`prw.call(words, payload, state_dir)` gives the answer, raises `prw.Refused(line)` on 1 and `prw.Broken(why)` on 2, a
timeout or a missing binary (one record in Errors: "bin/prw is missing or broken: <why>"). Its stand-in `fakes.Prw`
keeps the calls and gives set answers, for the callers' own tests. Python passes the state folder and every config
value the piece needs: prw reads no config.json until the settings piece (67).

What a call costs (measured 2026-10-29, the Mac at load 11 to 33):

| Start | Time |
|---|---|
| `prw libfile --help` | 5.7 ms (`/bin/echo`: 4.3 ms) |
| `python3 -c pass` | 33 ms |
| Python that imports prwatch | 650 ms |
| `prwatch.py get label` (pr-watch-ctl.sh runs it twice before every word) | 920 ms |
| the session guard's Python, before every tool call of a session | 250 ms |
| one SQLite move (BEGIN IMMEDIATE, read, compare, write, COMMIT) | 0.02 ms |

A prw call costs what any small program's start costs. The rule: one call per batch (every PR's picture in one call
per check), never one per log line, card field or loop step.

What must not move before its callers:

| Piece | Why it waits | Until |
|---|---|---|
| `log_action` (bin/core/log.py: 69 files, many processes) | a process per line is too slow | its last Python caller, the watcher; meanwhile each side writes its own lines in the same format |
| gh, git, Jira, tmux, the clock, file locks, the state folder | a process per call buys nothing | each gets its Rust twin with the first piece that needs it; the Python one goes with its last caller |
| the config's loading (bin/settings/loading.py) | every feature adds its defaults | piece 67; until then Python passes the values |
| `prwatch.report` (Errors) | it is called from everywhere | both sides write the records file under its lock |
| a step inside a Python loop (per PR, per card) | a process per item | it moves with its loop, or the loop sends one batch |
| a script an older install runs by its path (bin/jobwait.py, review-plan.py, nowhook.py) | an older version calls that path | a one-line script stays there and runs prw |
| a word sessions and skills run (`pr-watch-ctl.sh <word>`) | the skills and the guard's lists name it | the word stays and the ctl sends it to prw; at piece 43 the skills say `prw <word>` on all three |
| the watcher (pr-watchd.py, watch-prs.py) | it calls everything | last |

## PR Watch's public interface

DECISIONS "PR Watch's public interface is `prw <word> --json`" (2026-10-29): tools outside PR Watch, the dev tools
included, use only `prw` commands with `--json`, never its files; PR Watch never names a tool. Each command's JSON
carries a version, pinned by a test. The commands and the pieces that add them: `prw tables` (1), `prw state moves
--since` (2), `prw sessions` (17), `prw errors` (57), `prw health` (58), `prw cards` (37), `prw events --follow` (61).
Each of those pieces also moves the dev tool that reads the matching file today (the flow watch: state-machine.log
and dashboard-cards.json; the errors loop: the error records; the away watch: health.json and session-now.json) onto
its command.

## Crates

prw uses today: `zip` 2 (deflate only), with flate2, miniz_oxide, crc32fast and zopfli under it. Each new crate needs
the maintainer's yes (Q6) and comes with the piece that needs it.

| Crate | Version | Why | Piece |
|---|---|---|---|
| serde, serde_json | 1.0.229, 1.0.154 | the JSON in and out; the JSON state files | 1 |
| tracing, tracing-subscriber | 0.1.44, 0.3.23 | spans carry the PR, ticket and session; our formatter writes today's line | 1 |
| winresource (at build time) | 0.1.34 | on Windows each binary carries its description, "PR Watch" or "PR Watch Session", which Task Manager shows | 1 |
| rusqlite, bundled | 0.41.1 | SQLite in prw; bundled is one SQLite on all three systems; WAL, busy timeout, BEGIN IMMEDIATE | 2 |
| tokio, tokio-util | 1.54.1, 0.7.20 | `prw serve` and `prw host`: tasks, channels, Semaphore, JoinSet, CancellationToken; its Unix sockets and Windows named pipes | 16 |
| axum, hyper-util | 0.8.9, 0.1.21 | the routes; hyper-util is the client that passes the rest to the Python server, streams too | 16 |
| portable-pty, vt100, crossterm | 0.9.0, 0.18.1, 0.29.0 | `prw host` and `prw attach`: a session's terminal (ConPTY on Windows), its screen copy, raw mode and the window's size | 17 |
| askama | 0.16.1 | each card's HTML, its template checked when the code compiles | 20 (a session's screen) |
| htmx (a vendored JS file, not a crate) | 2.0.11 | the page swaps each card's HTML in; 16.9 KB gzip (Q11) | 20 |
| dirs, which, sysinfo, notify, keyring | 7.0.0, 8.0.6, 0.39.6, 8.2.1, 4.2.0 | per system: the home folder, finding gh, git and claude, the process list, watching files, saved secrets | with their pieces |
| tauri, with its autostart, notification, updater, single-instance, opener and positioner plugins | 2.12.5 | the window on all three | 29 |

Not taken: tracing-appender (see "Logs"); clap (the subcommands take few flags, the hand-written parser stays);
interprocess (tokio has the sockets and pipes; windows-sys, already under tokio, gives the pipe its owner); reqwest
until a piece needs HTTPS from Rust (Jira, the usage read: asked then); chrono or jiff until a piece writes local
times; Vite and TSX (the page moves to htmx); xterm.js goes (the page only watches).

## The state machine in Rust

Where Rust's tools pay off for this app, honestly:

| Tool | For PR Watch | Where |
|---|---|---|
| enums with an exhaustive match | yes, the most value | states, events, outcomes, owners: a new state does not build until every match says what it does (no `_` arm: clippy's `wildcard_enum_match_arm` denied in the tables) |
| a type for what a check may move | yes | `CheckMove::{Merged, Closed}` is all a check can send; every other fact is a field of its picture |
| channels: watch, mpsc, broadcast | yes, inside `prw serve` and `prw host` only | watch: the latest picture of a PR, exactly "no list of past facts"; mpsc: the hooks' events to a PR's task; broadcast: a host's output to its attached terminals, the page's stream |
| one task per PR | yes, in `prw serve` | piece 22; a worker, never the truth |
| `Arc<Mutex<T>>` | avoid for state | a lock shared by tasks is a second truth beside the db; only for a small cache with no `.await` inside (clippy's `await_holding_lock`) |
| SQLite transactions | required | many processes write: sessions' words, your clicks, the check, hooks, the owners. A channel cannot cross processes; a transaction can |

**The tables.** Each table is a module of its feature: an enum of its states, its rows as data (for the door, the
diagram and `prw tables --json`), and its per-state answers as matches the compiler checks:

```rust
pub enum Pr { Draft, InReview, Fixing, WaitsForGitHub, Pushing, Staged, YourCall, Held, BehindMain,
              ConflictsWithMain, CheckFailing, Reworking, Chat, Merging, MergeRefused, Merged, Closed }

impl Pr {
    pub fn word(self) -> &'static str { ... }     // "In review": stored, logged and shown as today
    pub fn owner(self) -> Owner {                 // no `_` arm
        match self {
            Pr::Draft | Pr::Held | Pr::YourCall => Owner::You,        // DECISIONS 2026-10-28: yours
            Pr::InReview => Owner::Session(Kind::Review),
            Pr::Pushing | Pr::Staged | Pr::BehindMain | Pr::Merging => Owner::App,
            ...
        }
    }
    pub fn limit(self) -> Option<Minutes> { match self { ... } }
    pub fn takes(self, picture: &Picture) -> Option<Pr> { match self { ... } }   // the facts it acts on now
}

pub enum Outcome { Review(ReviewEnd), Fix(FixEnd), Push(PushEnd), Rebase(RebaseEnd), Conflict(ConflictEnd),
                   Check(CheckEnd) }
pub enum FixEnd { FixesStaged, NothingToFix, YourCall }
pub fn next(state: Pr, done: &Outcome, picture: &Picture) -> Next {   // done picks the next
    match (state, done) { ... }
}
pub const ROWS: &[Row<Pr>] = &[row(&[Pr::Draft], Pr::InReview, &[By::You]), ...];
```

A word in the db that no enum knows parks its key with one line, never a panic. One unit test walks every state and
every outcome: each `next()` has its row, each state is reached, each state but an end has a way out.

**The store**, `pr-watch.db` in the state folder. Only prw opens it (Q2). WAL, busy timeout 5 s; the schema's version
is SQLite's own `PRAGMA user_version`, one numbered step per item that changes it.

```
states    (tbl, key, state, version, since, by, why, owner_job, parked, extra)   one row per key
moves     (id, tbl, key, frm, to, by, at, why, version, refused)                 each key's last moves
pictures  (tbl, key, at, facts)                                                   the latest picture, replaced
sessions  (id, job, ticket, pr, host, since, last_event, ...)                    from piece 14
items     (pr, item, kind, state, version, ...)                                   from piece 15
```

A key's rows go N days after its end state ("Keep logs for N days"), in the daily step: a delete.

**The door**: `prw state move | flag | forget | job | done | pictures`, each one `BEGIN IMMEDIATE` transaction:

1. read the key's row;
2. the sender read another version: refused as stale, one line;
3. ask the table: the state, the event and the sender give a row or none;
4. no row: until step 4 part 7, logged "would refuse" and kept; after it, the key parks with one line and nothing moves;
5. write the state, the version plus one, since, by, why and the owning job; add the move; commit;
6. one line in state-machine.log, today's words.

The same event twice changes nothing (a move to the state it is in; a done whose job was taken). Measured: four
processes moving one key 100 times each made 400 moves, none lost, in 0.25 s.

**The whole picture per check.** One call per check sends every PR's and ticket's picture (merged, closed, comments,
findings, behind main, checks, Jira's status, its subtasks). prw keeps the latest one per key; the state acts now on
what its `takes()` says; when its owner's job ends, `next()` reads the picture as it is then. No list of past facts.
Found tonight: the PR states are kept by the page's poll, not by the check (dashboard/server.py:827 `status()` calls
mine.cards(), which moves them at dashboard/mine.py:184), so with no page open no PR state moves. Step 4 part 3
moves the sending to the check.

**Owners.** Each state's owner is a match. The row keeps the job that owns it (a session's id, or the app's job).
Only that job's done moves the state; another's done is kept as a fact of the picture (step 4 part 1). A check sends
only Merged and Closed as moves. Draft, Held and Your call stay yours.

## The long-running prw: tokio where it fits

The one-shot subcommands stay synchronous: `prw state move` starts no runtime. tokio runs in the two long-running
kinds of prw: `prw serve` (the dashboard's front from piece 16, the owners from 22, the check loop at 73) and
`prw host`, one per session (from 17).

- **The front**, the strangler fig at the HTTP level. `prw serve` takes every request on the dashboard's address and
  the phone's listener. An address it has goes to its axum route; any other passes to the Python server, which it
  runs on an inner port, streams too. Each route piece moves one address and its card into it; at piece 71 the Python
  server goes. On Windows and Linux there is no Python server: an address not moved yet answers "not on this system
  yet".
- **One task per open PR** (piece 22), rebuilt from pr-watch.db when prw serve starts:

```rust
loop {
    select! {
        _ = stop.cancelled() => break,                                   // Stop, Quit, an update
        Ok(()) = picture.changed() => door.picture(&key, &picture.borrow()), // the latest picture only
        Some(event) = session.recv() => door.session(&key, event),          // its hooks: step ended, waits, closed
        _ = sleep_until(limit) => door.time_limit(&key),
    }
    // the door names the owner now; the task starts it once
}
```

- A tokio `Semaphore` caps the live sessions: one permit each, given back when its host ends (N a setting, 4 by default). The
  tasks live in a `JoinSet` under a `CancellationToken`: Stop and Quit end them cleanly.
- The db stays the truth: a one-shot prw still moves keys (a session's word, a click); the task reads the row again
  before it acts. A crash or a restart of prw serve loses nothing, and ends no session: the hosts are their own
  processes.
- In prw serve one thread owns the writing connection and takes its requests over a channel; readers use their own
  connections (WAL lets them read while it writes).
- One failing request or task must not stop the rest: from piece 16 the release profile unwinds on a panic (it aborts
  today, rust/Cargo.toml), and a task's panic is one record in Errors.

## Sessions

Decided (DECISIONS "Sessions run in `prw host` ...", 2026-10-29). Today sessions run in tmux, started in five places
(bin/reviews/launch.py:125, bin/devhands.py:268, bin/ticketmine.py:77, bin/background.py:422,
bin/threadreview.py:201), and PR Watch reads their screens to guess what they do (bin/core/paneinput.py:46-48,
bin/reviews/turn.py, frozen.py, tell.py:176). From piece 17:

1. `prw host <id>` starts one small process per session, "PR Watch Session" in Task Manager and Activity Monitor
   (`pr-watch-session` on Linux). It holds the session's hidden terminal (portable-pty: ConPTY on Windows, a
   pseudo-terminal on macOS and Linux), runs claude in it, and keeps a copy of its screen (vt100). It is started
   detached, not as prw serve's child, so it runs with no window open and through PR Watch's updates (the dtach and
   abduco model: attach and detach only).
2. One local socket per session in the state folder: a Unix socket on macOS and Linux, in a folder only you can open;
   a named pipe on Windows, with a security descriptor for your user only. Over it go attach, detach, keys, the
   window's size, a message (`prw send`) and the screen. Each side says its protocol version first; a host from an
   older version can still be watched.
3. `prw attach <id>` puts your terminal in raw mode (crossterm) and relays keys, output and the window's size. On
   attach the host sends its screen copy, then the live output, and your window's size goes to the session's
   terminal, so Claude redraws its own part. Why the copy and not only a resize nudge: the copy shows the screen as it
   is at once, also mid-output, and the page renders the same copy; a resize alone makes Claude redraw only its live
   area, not its finished lines, and only a program that redraws on a resize. Closing the window detaches; the
   session goes on. `prw sessions` lists them: id, job, ticket, PR, since, attached or not.
4. Open terminal (on the computer, never the phone) runs Settings › Terminal's command with `prw attach <id>`:
   Windows Terminal on Windows, Terminal on macOS, the system's default on Linux, or any terminal by its command
   (PowerShell, Ghostty, WezTerm, kitty ...).
5. The page only watches: Rust renders a session's screen as HTML with its colors, and htmx refreshes it every 2 s,
   on the computer and the phone. xterm.js, bin/terminal/, POST /api/terminal/open and keys sent through the page go,
   with their token and Origin rules for typing (piece 28, with tmux).
6. Claude Code's hooks report to prw: Stop (the step ended), Notification (it waits for an approval or for input),
   SessionEnd (it closed), and the PreToolUse guard (bin/guard/api.py:115-123 gives PreToolUse and Stop today). Each
   runs `prw event <session> <kind>`, which tells prw serve, or keeps the event in pr-watch.db while prw serve is
   down. A state's time limit catches a session that stalls; known dialogs are turned off at the launch.
7. A session ends when its job is done (its memory freed) and comes back with its memory (`claude --resume <id>`)
   when you open it or a new event needs it. One Claude process per session, always.

The host is a small binary of its own, not a copy of prw under a second name:

- Windows shows each file's own description, so the host must be its own file with its own version resource anyway
  (a link to prw.exe would read "PR Watch"); a copy would be all of prw built twice.
- It stays small (a terminal, a socket, vt100): much smaller than prw, which carries axum, SQLite and the rest, so a
  session starts fast and costs little memory.
- On Windows a running .exe cannot be overwritten: each version's host runs from its own copy in the state folder
  (`hosts/<version>/`), cheap for a small file, so an update never waits for a session and an old host ends with it.
- Signing is the same work either way: every executable of the Mac app is signed, ad hoc ("Releases"), and both ride
  beside the window as sidecars.
- Its protocol version lives in prw-core, so `prw attach` and the host stay in step; an older host can still be
  watched.

Linux keeps 15 characters of a process's short name, so `top` shows `pr-watch-sessio`; `ps -f` shows it whole.

The session adapter in prw-core is the one place this lives (start, attach, send, screen, events, close, resume), with
a stand-in that plays a script for tests. Headless `claude -p` stays an option for kinds nobody opens (reviews),
later. Each kind leaves tmux in its own piece; at piece 28 tmux goes, and three DECISIONS entries change with it:
"Reviews run in the background ... inside tmux", "pr-watch's tmux sessions run on its own tmux server", and tmux in
"PR Watch knows only the tools it runs on". The dev tools' runners (tmux too) are decided apart (Q9).

## What differs per system

| What | Core adapter | macOS | Windows | Linux | Tested crate or plugin |
|---|---|---|---|---|---|
| a session's terminal | session | pseudo-terminal | ConPTY | pseudo-terminal | portable-pty; vt100 keeps the screen |
| a session's socket | session | Unix socket | named pipe, your user only | Unix socket | tokio's own; windows-sys for the pipe's owner |
| your terminal in raw mode, its size | attach | | | | crossterm |
| Open terminal's command | Settings › Terminal | Terminal | Windows Terminal | the system's default | a table per system, or any command |
| start at login | the window | login item | Run key | ~/.config/autostart | tauri-plugin-autostart |
| notifications | the window | Notification Center | toast | D-Bus | tauri-plugin-notification |
| the state folder | home | ~/.pr-watch | %USERPROFILE%\.pr-watch | ~/.pr-watch | dirs |
| the updater | updates | the app swapped | its installer | AppImage | tauri-plugin-updater |
| watching files | watch | FSEvents | ReadDirectoryChanges | inotify | notify |
| finding gh, git, claude | programs | PATH, Homebrew's places | PATH, .exe and .cmd | PATH | which |
| is a process alive | processes | the process list | the process list | the process list | sysinfo |
| saved secrets (Claude's login for the usage read) | secrets | Keychain | Credential Manager | Secret Service | keyring |
| a file's lock | files | flock | LockFileEx | flock | Rust's own `File::lock` (tested tonight: it and Python's flock keep each other out) |
| opening a link or a folder | the window | open | start | xdg-open | tauri-plugin-opener |

Each adapter has its stand-in, and every piece's tests run on all three systems (Q7: where).

## Logs

- Both sides write the same line to the same files: `<YYYY-MM-DDTHH:MM:SSZ> <one line, at most 1000 characters>`,
  as log_action does. One test writes a line from each side and reads both back.
- The Rust side writes through tracing. Spans carry the PR, ticket, session and job; the line names them in today's
  words ("pr orders#167: Pushing → In review by app v8").
- The writer opens the file for each line, in append mode: it follows the daily step's rename on all three systems,
  and one line is one write, so lines of many processes never mix. At a few dozen lines a minute it costs nothing.
- Machines read rows, not lines: the moves are rows (`prw state moves --since <day> --json`), which the flow watch
  and the self-check (bin/selfcheck/flow.py) read from step 4 part 7 on. A log stays text for people.
- tracing-appender is not taken (Q3): its daily file has the date in the live file's name (`actions.log.2026-10-29`),
  rolls at UTC midnight inside each process, keeps old files by count and never compresses; its background writer
  loses the lines still queued when a release build aborts on a panic. The decision's one daily step stays: each log
  renamed into `archive/<name>-YYYY-MM-DD.log.gz`, the days past N deleted (bugs/app-lifetimes in Python now,
  `prw logs rotate` at piece 72).

## The window and the page

- Tauri replaces the Swift app (pieces 29, 30): the menu-bar icon fed by the stream (the tray on Windows and Linux),
  the panel under it, the dashboard window, the first paint, the page's start guard, Quit and Reopen, the updater. It
  starts `prw serve` as its sidecar.
- The page moves to htmx card by card: each route piece returns its card's HTML (askama, from the same enums and
  state), the page swaps it in, and its Preact part goes in the same item. JS islands stay: the charts, drag and drop.
  The page stays a web page, so Tauri shows it on all three and the phone keeps working.

## Releases

Today one workflow, .github/workflows/release-dmg.yml, runs on a Mac (`vars.MACOS_RUNNER || 'macos-latest'`, line
23) at each pushed tag: the tests, then bin/build-app.sh (the Swift app and the DMG; Developer ID and notarization only
when the secrets exist, else ad hoc), and it attaches the DMG, `prw-<tag>` and their `.sha256` to the release.
bin/updates swaps the app from the release (bin/updates/appinstall.py). Actions is off on the company GitHub, which has
no hosted Windows or Linux runners; a private copy on github.com is kept in step by origin's second push address
(dev/queue/items/public-copy-on-the-maintainer-s-public-github.md).

From pieces 29 and 30:

- Three installers per release, each built on its own system by Tauri's bundler: `.dmg` on macOS, `.msi` and `.exe`
  (NSIS) on Windows, `.AppImage` and `.deb` on Linux. Each holds three executables: the window ("PR Watch"), `prw`
  and "PR Watch Session", the last two as the window's sidecars.
- One release workflow, a matrix of the three systems (tauri-action), on the runners Q7 gives. Every file has its
  SHA-256 beside it.
- No paid certificates (DECISIONS 2026-10-29): the Windows installer is unsigned, the Mac app is signed ad hoc. The
  README and each release's notes say how to open it the first time: on Windows "More info", then "Run anyway"; on
  the Mac, System Settings › Privacy & Security › "Open Anyway"; on Linux nothing.
- Tauri's updater plugin replaces bin/updates' app swap. Each system has one update file on a fixed release, replaced
  whenever that system builds, signed with PR Watch's own free updater key (its public half in the app, its private
  half a secret of the workflow); the app checks the signature before it installs. The releases are private for now,
  so the app reads them with gh's login. PR Watch's own rules stay: the swap only between two checks, What's new, the
  Update dialog; a running session goes on in its host.
- A cost of ad hoc signing on the Mac: a keychain item allowed to one build asks again after an update, since each
  build's signature differs. Only the usage read touches the keychain, and it is off until you turn it on.
- It deletes bin/build-app.sh's Swift and DMG parts (app/ goes with the Swift app), release-dmg.yml (the matrix
  replaces it) and bin/updates' app download and swap (appinstall.py, swap.py's app path). `prw-<tag>` stays, one per
  system, for a checkout with no cargo.
- How often the three build: Q8.

## When Windows and Linux work end to end

When the last Python piece is gone (73, the watcher) and the window is Tauri (29, 30). Until then they build and pass
their tests on every item, and the window opens there for development. A preview sooner is Q10.

## The order of the pieces

Riskiest and most valuable first; step 4 first. Sizes S, M, L; an XL is split.

**A. The state machine**

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 1 | sm-step4-0a: the ten state tables into prw (the nine the door keeps, and the review map's), `prw tables`; the lane's ground | L | rust-lane; Q5's four items | the door needs the rows where it lives; the ground (layout, adapter, prw required, three systems) proven on a piece with no change in behaviour |
| 2 | sm-step4-0b: the store and the door in prw | L | 1 | every later part writes here: the riskiest change first |
| 3 | sm-step4-1: refused moves park; done never dropped | M | 2 | API-4664, the first failure of 2026-10-28 |
| 4 | sm-step4-2: Pushing owns the branch | M | 3 | orders#167, the second |
| 5 | sm-step4-3: the whole picture each check, log-only | M | 4 | proves the rule before it decides; the check sends it, not the page |
| 6 | sm-step4-4: the kept state decides | L | 5, quiet days | the working-out goes |
| 7 | sm-step4-5: done picks the next | M | 6 | the owners' outcomes as one checked match |
| 8-11 | sm-step4-6a, 6b, 6c, 6d: the ticket's step on events | M each | 7 | mergedend, finish, subtasks, sweep go |
| 12 | sm-step4-7: the door refuses every move with no row | S | 11, 3 clean days, a yes | switched on by a release, never by itself |
| 13 | sm-step5-6: "change asked" is an event; Reworking holds the merge | M | 12 | unparks chat-sessions-tell |
| 14 | session-owner-one-record, into this lane | L | 13 (Q5) | one record per session; the session pieces build on it |
| 15 | sm-step6-3: a PR's items as rows | L | 14 | the push and the cards read one state |

**B. The long-running prw and the sessions** (tokio arrives at 16)

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 16 | rust-serve: `prw serve`, the front; every address passes to Python | L | 1 | every route and the owners live behind it |
| 17 | rust-session-host: `prw host`, `prw attach`, `prw sessions`, `prw send`; no kind uses them yet | L | 1 | the one way to run a session on all three systems |
| 18 | rust-session-kinds: the fix, conflict and check sessions run in hosts; Open terminal runs `prw attach` | M | 17, 14 | the state machine's own sessions first |
| 19 | rust-session-events: hooks report; ended when done; back with its memory | M | 18 | no more guessing from screens; memory freed |
| 20 | rust-session-screen: the page watches a session (HTML every 2 s, phone too) | M | 19, 16 | the first htmx card: askama and htmx arrive |
| 21 | rust-session-terminal: Settings › Terminal, its command per system | S | 18 | any terminal by command |
| 22 | rust-owners: one task per PR; the cap | L | 19, 7 | the state machine drives the process, as the maintainer asked |
| 23 | rust-guard: the PreToolUse guard in prw, every tool but Bash | L | 1 | 250 ms per tool call today; no Python on Windows |
| 24 | rust-guard-bash: the guard's Bash rules | M | 23 | its shell parsing |
| 25 | rust-session-reviews: review sessions in hosts; the review timer's loop into prw serve | L | 22 | the most sessions at once |
| 26 | rust-session-tickets: plan and build sessions in hosts | L | 22 | they sat 12 h idle on 2026-10-29 |
| 27 | rust-session-chats: chat sessions in hosts | M | 22 | the last kind |
| 28 | rust-tmux-goes: tmux, core/tmux.py, the page's terminal (xterm.js, bin/terminal/, POST /api/terminal/open, the page's keys) | M | 25, 26, 27 | nothing runs in tmux any more |

**C. The window**

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 29 | rust-window: Tauri replaces the Swift app; prw serve its sidecar; tray, panel, autostart, notifications | L | 16 | its packaging risks on three systems show early |
| 30 | rust-releases: three installers by Tauri's bundler in one matrix workflow; Tauri's updater replaces the app swap; build-app.sh's DMG part, release-dmg.yml and the app swap go | L | 29 | an update must never split the window from prw |

**D. The app's own jobs** (the git and gh twins arrive)

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 31 | rust-push: Pushing's job (one commit, a lease, the replies) | L | 22 | GitHub writes; the job orders#167 lost |
| 32 | rust-merge: Merging's job | M | 31 | |
| 33 | rust-rebase: Behind main's job, Rebase now | L | 31 | |
| 34 | rust-conflict-check: the trial merge that reads "conflicts" | M | 33 | |
| 35 | rust-check-rerun: Check failing's one rerun | M | 31 | |

**E. The check's steps** (each `prw check <step>`, called by the Python watcher on macOS until 73)

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 36 | rust-check-read: the GitHub read, four repos at once, every call timed | L | 31 | the check's core |
| 37 | rust-check-cards: the cards' read and the pictures from the same facts | L | 36 | |
| 38 | rust-check-events: events.log, notifications, the automatic review's decision | M | 36 | |
| 39 | rust-check-jira: the Jira read | M | 37 | |
| 40 | rust-check-after: the after-check hooks, one item each (merged, team comments, main red, old state, errors recovered, chat sweep, plan usage, tickets) | S or M each | 37 | |
| 41 | rust-check-health: the network pause and the health step | M | 36 | |
| 42 | rust-check-update-look: the look for a release | M | 30 | |

**F. The session words** (behind `prw ctl`)

| # | Piece | Size | Needs |
|---|---|---|---|
| 43 | rust-ctl-front: pr-watch-ctl.sh runs `prw ctl`; a word not moved goes to its script; the skills say `prw` | S | 16 |
| 44 | `open`, `ack`, `not-mine` | M | 15 |
| 45 | `fixes-staged`, `post-replies`, `net-failed` | M | 31 |
| 46 | `conflicts-solved`, `conflicts-call` | S | 33 |
| 47 | `reply` | M | 15 |
| 48 | `comment` | M | 15 |
| 49 | `change`, `change-done` | M | 15 |
| 50 | `claim`, `unclaim` | M | 14 |
| 51 | `wait`, `unwait` | M | 32 |
| 52 | `step`, `ask`, `unask`, `question`, `decided`, `repo` (split past L) | L | 26 |
| 53 | `claim-ticket`, `unclaim-ticket`, `ticket-needed` | S | 52 |
| 54 | `now` and the Stop hook's line | S | 19 |
| 55 | `chat`, `ticket-draft` | M | 27 |
| 56 | `code`, `board`, `prs`, `pr-checks`, `refs` | M | 36 |
| 57 | `errors`, `errors-ack`, `report` | M | 16 |
| 58 | `health`, `mac-waits`, `switches`, `paths` | S | 22 |
| 59 | `review-stop`, `review-now`, `review-mine`, `queue-order` | M | 25 |

**G. The routes, each with its card** (each item deletes the Preact part it replaces)

| # | Piece | Size | Needs |
|---|---|---|---|
| 60 | the state map: /api/map, /api/map/diagram, /api/map/review, /api/map/review/diagram; ui/statemap goes | M | 20, 15 |
| 61 | the stream: /api/stream in prw serve (a broadcast channel; files watched by notify); the cards refresh on it | M | 16 |
| 62 | My tickets: its clicks (start, stop, build), its reads, its answers; three items | M each | 52 |
| 63 | Jira's routes: jiramove(s), instructions, newticket | M | 62 |
| 64 | Errors: /api/errors, acknowledge, page-error | M | 57 |
| 65 | Sessions, runs, activity, logs (the archive's .gz) | M | 25 |
| 66 | the small ones: waits, merged, teamcomments, refs, approve, whatsnew, phone, usage; one item each | S or M | 16 |
| 67 | Settings: config, undo, rollback, rules, presets, ui; the config's loading moves, so prw reads config.json itself | L | 16 |
| 68 | the switch words (`auto-*`, `mine-review-*`, `ticket-*`, `notify-*`, `auto-review-hours`) | M | 67 |
| 69 | My PRs and the reviews' cards: /api/status, summary, health, /api/action by its groups | L, split | 37 |
| 70 | the setup wizard, per system (gh, git, Claude Code found or installed) | L | 30 |
| 71 | the pages, vendor files and fonts; the Python server goes | M | 70 |

**H. The watcher last**

| # | Piece | Size | Needs | Why here |
|---|---|---|---|---|
| 72 | rust-log-rotate: the daily step into archive/ | S | bugs/app-lifetimes | one caller, the watcher's day |
| 73 | rust-watcher: the check loop in prw serve (the tick, Check now, Manual, working hours, the swap between checks) and its words (`status`, `run`, `shutdown`, `power-on`, `quit`, `reopen`, `events`, `log`, `notify-test`); the LaunchAgent goes, the window starts prw; pr-watchd.py, watch-prs.py, prwatch.py and core/log.py go | L | all | it calls everything. Then Windows and Linux work end to end |

## Decided

The maintainer, 2026-10-29: "all your picks". Each answer below is the pick it was asked with.

1. Step 4 part 0 is two items: 0a the tables and the lane's ground, 0b the store and the door.
2. Only prw opens pr-watch.db; Python reads and writes it through prw, one call per request. This replaces "Python's
   own sqlite3" in "Reuse what time has tested".
3. Logs go through tracing and tracing-subscriber, not tracing-appender; the decision's daily step stays.
4. prw is required: install fails without it, and an update of a checkout rebuilds or downloads it.
5. The bugs lane builds flow-truth-step-API-4664, subtask-waits-for-sibling, sm-step5-4 and sm-step5-5 before piece 1;
   session-owner-one-record moves into this lane as piece 14.
6. The crates above, each with its piece.
7. Windows and Linux build and test on the private copy on github.com: the maintainer's Windows PC as its self-hosted
   runner, Linux in Docker on this Mac, macOS on this Mac; GitHub's hosted runners once the public copy is out. This is
   the maintainer's ask that "no workflows unless the maintainer asks" needs.
8. macOS builds its installer at every release; Windows and Linux once a day and on the maintainer's word; all three at
   every release once hosted runners build them.
9. The dev tools stay on this Mac; WSL2 runs them when the maintainer builds from Windows.
10. A Windows and Linux preview comes early: after the app's jobs (35), the check's steps, its loop and My PRs' cards
    come next; on Windows and Linux a feature not moved yet is off.
11. The weight budget is raised for htmx (16.9 KB gzip); Preact goes with its last component and xterm.js with tmux.
12. The cap on live sessions is a setting, 4 by default. The Mac's memory ran out on 2026-10-28 because of fseventsd
    (70 GB), not sessions (150 to 310 MB each).
13. The state folder is `%USERPROFILE%\.pr-watch` on Windows, `~/.pr-watch` on macOS and Linux.
