# PR Watch in Rust: built beside the old app, switched in one go

The plan of the `rust` lane: `prw` is built beside the old Python app until it does all the old app does, runs
read-only beside it for a few days, and then replaces it in one install. It follows DECISIONS "PR Watch's backend is
rebuilt in Rust beside the old app and switched in one go" (2026-10-29, its evening Then), "PR Watch runs on Windows,
Linux and macOS", "The page moves to htmx, card by card", "Sessions run in `prw host` and open in your own terminal
with `prw attach`", "What people see is named PR Watch and PR Watch Session", "PR Watch's public interface is `prw
<word> --json`", "The Rust plan's choices", "A PR's state is kept and owned" (2026-10-28, with its Thens and the
priority of 2026-10-29), "Reuse what time has tested", "PR Watch has a plugin architecture", "Every chat can read
everything the app knows" and "Everything PR Watch writes on the user's Mac has one owner and a lifetime".

The maintainer, 2026-10-29: "historical consistency is not important, what is the fastest way to migrate to the new
devboard and the new rust backend", then "yes to all five and the split". The questions are at the end, each with my
pick first.

Where we start (measured 2026-10-29): 68,000 lines of Python in `bin/` (662 files) and 5,000 in `dashboard/`; about
100,000 lines of tests, and 364 of the 374 test files import the Python, so none of them can check `prw`. `prw` has one
word (`libfile`, 589 lines). The Swift app is 1,513 lines; the page is 158 components, about 12,400 lines of JS. The
Rust lane had shipped nothing: its one item parked on "no answer from windows, linux, macos".

## The rules

1. **Beside, not inside.** prw is a program of its own. No Python caller switches to it, no Python fallback, no
   passthrough: no `prw serve` handing an address to Python, no `prw ctl` handing a word to a script. The old app runs
   as today until the switch.
2. **Its own state.** prw keeps its state in its own `pr-watch.db`, empty at its first start. Nothing is imported: the
   old JSON state, logs and records stay behind. It reads `config.json` as it is, the settings you keep: the same file,
   the same keys the page saves.
3. **Its spec is DECISIONS and the docs.** The Python is only a reference for what a rule means. No matching of the old
   words, log lines, exit codes or JSON, except the JSON the page reads: the page is unchanged until after the switch,
   so each address keeps the fields the page's code reads ("Tests").
4. **Outside tests first.** Each item writes its tests from its spec before its code and sees them fail. They run prw's
   words and addresses as a process and import no PR Watch code. A test that cannot fail first says why in the commit.
5. **It ships on this Mac.** An item ships when `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
   `cargo test` pass on this Mac. Windows and Linux run once a day on main's head, never before a ship; a red system is
   a line in queue.log and a dev board notification, a silent one a line (the runner's `runner/ts/cargo.ts` and
   `runner/ts/systemsday.ts`). A fix item in this lane waits for the maintainer's word: `QUEUE_FIX_ITEMS` there is off
   ("I wanna see as much progress as possible on mac first", 2026-10-29).
6. **No new macOS-only code.** What differs per system sits behind one core adapter, with a stand-in for tests ("What
   differs per system"). The one exception is the trial's starter, which goes with the trial.
7. **Cargo by its path**, `$HOME/.cargo/bin/cargo`, never through PATH.
8. **Python only gets fixes.** Until the switch the old app gets only the fixes you need now. A feature waits for its
   part in Rust: the queued features are folded into these items or wait for the switch.
9. **The page and the Swift app stay.** `prw serve` serves the page's files as they are and the JSON their addresses
   read. htmx cards and the Tauri window come after the switch.
10. **Every outside write goes through an adapter's write side:** a GitHub write, a git push, a Jira write, a session's
    start, a notification, a file outside prw's state folder. The trial runs read-only by swapping that side.

## The layout

The plugin architecture's three layers, held by Cargo itself: a crate uses only what its Cargo.toml names, and a
circle does not build.

```
rust/
  Cargo.toml          the workspace; each crate's version pinned once ([workspace.dependencies])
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
- One test reads `cargo metadata` and fails a dependency that goes up a layer, an add-on deeper than two levels, a
  circle, or a prw crate among the outside tests' dependencies.
- The types are the typed contracts: the compiler checks every api, so pyright has no Rust twin.
- `libfile` moves into a feature crate of its own, unchanged.

## Tests

- **Outside tests** live in `rust/prw/tests/`. prw is a bin-only package, so they can only run the built binary
  (`CARGO_BIN_EXE_prw`); their one dev-dependency is `testkit`.
- **The testkit:** a sandbox (a temp state folder, a config.json, a temp HOME) and the fakes, small Rust programs so
  they run on all three systems: a fake gh that answers from a world file and logs each call, a fake claude that plays
  a script (it runs prw's words and fires the hooks), a fake Jira (an HTTP server inside the test), and git remotes as
  temp bare repos. Nothing reaches GitHub, Jira, Claude, the old app or your own settings.
- **Unit tests** in each crate run on core's stand-ins, in seconds.
- **The page's reads:** each address the page reads has a shape file, `rust/prw/tests/shapes/<address>.json`: the
  fields the page's code reads, written from `dashboard/index.html` and `dashboard/ui/*`. A test fails a missing field
  or a wrong type. Each tab also gets one run in headless Chrome on `prw serve` (Chrome for Testing's headless shell,
  `$CHROME`, with its own profile): the page starts with no script error and draws the sandbox's cards.
- Time-based rules use the clock (`PRW_NOW`), never long sleeps. Coverage by `cargo llvm-cov` on this Mac (dev only),
  no cap, aiming at 100 %.

## PR Watch's public interface

DECISIONS "PR Watch's public interface is `prw <word> --json`": tools outside PR Watch, the dev tools included, use only
`prw` words with `--json`, never its files. Each answer carries a version, pinned by a test. The words and the items
that add them: `prw tables` and `prw state moves --since` (rust-door), `prw sessions` (rust-host), `prw cards`
(rust-cards), `prw errors`, `prw health` and `prw events --follow` (rust-errors-health).

The old app keeps running until the switch, so the dev tools (the flow watch, the errors loop, the away watch) keep
reading it until then and move onto these words in one tools item at the switch.

## Crates

prw uses today: `zip` 2 (deflate only), with flate2, miniz_oxide, crc32fast and zopfli under it. Each crate comes with
the item that needs it.

| Crate | Version | Why | Item |
|---|---|---|---|
| serde, serde_json | 1.0.229, 1.0.154 | JSON in and out | rust-ground |
| tracing, tracing-subscriber | 0.1.44, 0.3.23 | spans carry the PR, ticket and session; our formatter writes the line | rust-ground |
| rusqlite, bundled | 0.41.1 | pr-watch.db; one SQLite on all three systems; WAL, busy timeout, BEGIN IMMEDIATE | rust-ground |
| dirs | 7.0.0 | the home folder per system | rust-ground |
| flate2 | the one under zip | the log archive's gzip | rust-ground |
| winresource (at build time) | 0.1.34 | each Windows binary's description, "PR Watch" or "PR Watch Session", which Task Manager shows | rust-ground |
| tokio, tokio-util | 1.54.1, 0.7.20 | prw serve and prw host: tasks, channels, Semaphore, JoinSet, CancellationToken; Unix sockets and Windows named pipes | rust-host |
| portable-pty, vt100, crossterm | 0.9.0, 0.18.1, 0.29.0 | a session's terminal (ConPTY on Windows), its screen copy, raw mode and the window's size | rust-host |
| axum | 0.8.9 | the routes | rust-serve |
| which | 8.0.6 | finding gh, git and claude | rust-github-read |
| sysinfo | 0.39.6 | is a process alive | rust-sessions |
| keyring | 4.2.0 | the usage read's saved login | rust-usage |
| reqwest, with rustls (new, Q1) | pinned at its item | Jira's REST API and the usage read over HTTPS | rust-jira |
| jiff (new, Q1) | pinned at its item | local time: the working hours, a reminder's day | rust-check-loop |
| qrcode (new, Q1) | pinned at its item | the phone's QR code (else bin/phone/qr.py ported, 259 lines) | rust-serve |
| sha2 (new, Q1) | pinned at its item | an update's SHA-256 | rust-updates |

After the switch: askama 0.16.1 and htmx 2.0.11 (a vendored file, 16.9 KB gzip) for the htmx cards; tauri 2.12.5 with
its autostart, notification, updater, single-instance, opener and positioner plugins for the window. Not taken:
hyper-util (no passthrough any more), tracing-appender ("Logs"), clap (the words take few flags; one hand-written
parser), interprocess (tokio has the sockets and pipes), notify (the stream reads SQLite's data_version, no file is
watched), Vite and TSX (the page moves to htmx).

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
items     (pr, item, kind, state, version, since)                         rust-pr-items
sessions  (id, kind, key, pr, job, host, claude_id, since, last_event)    rust-sessions
would     (at, key, act, detail)                                          rust-trial
```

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

prw refuses every move with no row from its first item: it has no log-only phase. What the old door learned from its
"would refuse" lines, the trial learns instead: every move prw refuses during the trial is a line in its report, and
the switch waits for none.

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
  rust/Cargo.toml), and a task's panic is one record in Errors.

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
   dev/mockups/session-view/).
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
| is a process alive | processes | the process list | the process list | the process list | sysinfo |
| saved secrets (the usage read) | secrets | Keychain | Credential Manager | Secret Service | keyring |
| local time | clock | the system's zone | the system's zone | the system's zone | jiff |
| notifications | notify | the Swift app's `--notify` until Tauri | a stand-in until Tauri | a stand-in until Tauri | tauri-plugin-notification after the switch |
| opening a link or a folder | open | open | start | xdg-open | tauri-plugin-opener after the switch |
| the updater | updates | the app swapped from the release | after the switch (Tauri) | after the switch (Tauri) | tauri-plugin-updater after the switch |
| start at login | the window | the Swift app's login item | after the switch | after the switch | tauri-plugin-autostart after the switch |

Each adapter has its stand-in, and every item's tests run on all three systems once a day.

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

## The read-only trial

The parallel run of GitHub's Scientist: the old app is the control, prw the candidate. Only the old app acts.

- `prw serve --read-only --state-dir ~/.pr-watch-trial` runs beside the old app on this Mac, the only place the old
  app runs. It reads `~/.pr-watch/config.json` and never writes it; it has its own empty pr-watch.db and its own port.
- At each check it reads GitHub and Jira and decides. It writes nothing outside its folder: each adapter's write side
  becomes "would", one row and one line in `would.log` (when, key, act, detail). No session starts, no notification
  goes out.
- A job it would start stays running until the next pictures show its effect (a review at its head, a new head, a
  rebase, a merge, a Jira status), then is done with the outcome the facts give; not seen within its state's limit, it
  is done "not seen". So prw's states follow what the old app really did.
- Its page runs on its own port, every POST refused with "read-only trial: nothing done", so you can look at prw's
  cards beside the old ones.
- `prw trial start | stop | status` keeps it running on this Mac with a LaunchAgent, `local.pr-watch-trial`. That
  code goes with the trial after the switch (Q3).
- The report, `prw trial report [--since <day>] [--json]` and its page (GET /trial): the old app's acts read from its
  logs (state-machine.log, actions.log, sessions.log, events.log, and their kept days in archive/) through one table
  of line patterns, beside prw's would rows. They are matched by PR and act within two check intervals and listed per
  act kind: both, old only, prw only. Each mismatch shows prw's picture at that time; prw's refused moves are listed;
  old lines no pattern knows are counted.
- They agree when all three lists are empty over three working days in a row (Q2). Then the maintainer reads the
  report and says go.
- Not compared: what happens only inside a session's folder (staged fixes, a session's own words). No prw session
  runs in the trial; the effects on GitHub and Jira are compared.

## The switch

One release, cut on the maintainer's word after the report agrees, at a quiet time: no ticket session working (the old Update
dialog waits for the running jobs).

1. **The Swift app** (app/PRWatch.swift) starts prw instead of Python:
   - `startServer` (:236) runs `<home>/bin/prw serve`, not `/usr/bin/python3 <home>/dashboard/server.py` (:239-241).
     It reads the same first line, `http://127.0.0.1:<port>/?t=<token>` (:262).
   - `stopEverything` (:466) runs `prw quit` and `reopenWatcher` (:503) `prw reopen`, not `bin/pr-watch-ctl.sh
     quit|reopen` (:474, :506).
   - `report` (:947) runs `prw report`, not `/usr/bin/python3 bin/prwatch.py report` (:953).
   - `toolsInstalled` (:196) no longer asks for /usr/bin/python3 and the Command Line Tools.
   - The rest stays: /api/summary and /api/stream for the menu bar, `--notify`, the relaunch after a swap.
   - bin/build-app.sh puts prw and the host in the app (both CPUs, signed ad hoc) and no Python.
2. **The install**, `prw install --switch`, run once by prw serve's first start and by `./install.sh`:
   - the LaunchAgent `local.pr-watch` is booted out and its plist removed from ~/Library/LaunchAgents/. It ran
     `/usr/bin/python3 <repo>/bin/pr-watchd.py` every check interval (launchd/pr-watch.plist.template); prw serve,
     started by the app, runs the checks itself;
   - the old app's tmux server and its sessions end, once none of them works;
   - the skills: skills-prw/ (rust-skills) becomes the installed skills, merged with your edits as an update does;
   - Claude Code's settings: the SessionStart hook (session_list) and the permission rules name prw's words;
   - a fresh pr-watch.db in ~/.pr-watch; the old JSON state, logs and records stay where they are (an item after the
     switch deletes them);
   - the trial's LaunchAgent and folder are removed.
3. **First sight** (above): no burst of reviews. A ticket with no PR whose session ran in the old app starts again from
   Start.
4. **The dev tools** move onto prw's public words in one tools item, queued at the switch.
5. **Back out:** the previous release; its Install writes its LaunchAgent again, and its old state is where prw left
   it.

## The order of the items

Riskiest and most valuable first. Each item is sized for one runner session (S, M or L; an M or L gets a plan session
first). Each ships on this Mac's cargo checks. Once queued, an item's text is dev/queue/items/<id>.md; its "Folds:" line
names the queued items it replaces (the parked state machine and rust-* items among them).

| # | Item | Size | Needs | Why here |
|---|---|---|---|---|
| 1 | rust-ground: the layered workspace, prw-core, the testkit | L | | everything builds on it; the testkit makes outside tests possible |
| 2 | rust-door: the tables and the door in pr-watch.db; refused parks | L | 1 | every later part writes here: the riskiest change first |
| 3 | rust-pr-flow: a PR's state kept and owned; done picks the next by the priority | L | 2 | why we move: orders#167, orders#170, API-4664 |
| 4 | rust-github-read: one check's read in GraphQL batches; a stuck repo fails alone | L | 3 | real pictures; gh on three systems |
| 5 | rust-host: prw host, prw attach, prw sessions | L | 1 | the one way to run a session on all three systems: its risk shows early |
| 6 | rust-serve: the unchanged page, its token, stream and phone listener | L | 1 | every route lives behind it; you can look at prw from here on |
| 7 | rust-cards: My PRs, the review bands, the summary, the Stages map | L | 4, 6 | the page's main read, from kept states |
| 8 | rust-guard: one word table per session kind; the PreToolUse guard | L | 1 | the boundary every session runs inside |
| 9 | rust-sessions: sessions by job; one record per session | L | 3, 5, 8 | the state machine starts its owners |
| 10 | rust-session-events: hooks, done ends, resume, the page's terminal, the Sessions sheet | L | 6, 9 | no more guessing from screens |
| 11 | rust-check-loop: the loop in prw serve, its events and notifications | M | 7 | the LaunchAgent can go |
| 12 | rust-pr-items: findings, comments, handed changes, failing checks as rows | M | 3 | the push and the cards read one state |
| 13 | rust-push: the git adapter and Pushing's job | L | 4, 12 | GitHub writes; the job orders#167 lost |
| 14 | rust-fix: Auto-fix and the fix session's words | L | 9, 13 | the most used session |
| 15 | rust-rebase: Behind main, Rebase now, stacks, conflicts | L | 9, 13 | |
| 16 | rust-merge: reviewers, checks, waits, Auto-merge | L | 9, 13 | |
| 17 | rust-review-queue: when passes start; the queue; one held record | L | 7, 9, 11 | the most sessions at once |
| 18 | rust-review-pass: the review session's words, the lock, the verdict, the AI note | L | 17 | |
| 19 | rust-private-review: findings with marks, the read of staged work | M | 12, 18 | |
| 20 | rust-jira: the adapter, My tickets' reads, Jira moves | L | 11 | |
| 21 | rust-ticket-flow: a ticket's step kept; subtasks; reminders | L | 3, 20 | API-4664 |
| 22 | rust-ticket-work: Start, plan and build sessions, their words | L | 9, 21 | |
| 23 | rust-chat: the chat part, the read list, sessions told, the Ticket chat | L | 22 | |
| 24 | rust-new-ticket: the New ticket chat, ticket-needed asks | M | 20, 23 | |
| 25 | rust-errors-health: Errors, Health, Activity, Logs, events | L | 9, 11 | |
| 26 | rust-settings: config.json, Undo, presets, rules, switches, refs | L | 6, 13 | |
| 27 | rust-usage: the plan read, the limits that hold passes | M | 17, 26 | |
| 28 | rust-setup: the first-run setup, `prw install`, Uninstall | L | 26 | the switch's install |
| 29 | rust-updates: the release check, the app swap, What's new | L | 9, 28 | after the switch prw brings its own next release |
| 30 | rust-skills: the shipped skills in prw's words | M | 14, 15, 16, 19, 22, 24 | the switch installs them |
| 31 | rust-trial: prw read-only beside the old app | M | 10, 14, 15, 16, 19, 24, 25, 27, 29 | the parallel run |
| 32 | rust-trial-report: the old app's acts beside prw's | M | 31 | the switch waits for it |
| 33 | rust-switch: one install makes prw the app | L | 30, 32 | |

## After the switch

- The page moves to htmx card by card: each route returns its card's HTML (askama, from the same enums and state),
  the page swaps it in, and its Preact part goes in the same item. The session's screen in the page (look A) is the
  first card. xterm.js and the page's terminal go; Open terminal runs Settings › Terminal's command with `prw attach`.
- The Tauri window replaces the Swift app; three installers per release from one matrix workflow; Tauri's updater
  replaces the app swap. Then Windows and Linux work end to end.
- The Python goes: bin/, dashboard/*.py, the Python tests, the old app's state files in ~/.pr-watch.
- The dev tools read only prw's public words.
- The features that waited for the switch (the sort of 2026-10-29), each built on prw.

## Decided

The maintainer, 2026-10-29 evening, "yes to all five and the split" (DECISIONS a935071cc):

1. A Rust item ships when cargo fmt, clippy and its tests pass on this Mac; Windows and Linux run once a day on main's
   head, a red system becomes a fix item. (Later that night, "I wanna see as much progress as possible on mac first": a
   red system is a line in queue.log and a dev board notification for now; the fix item waits behind `QUEUE_FIX_ITEMS`.)
2. Python gets only the fixes you need now; a feature waits for its part in Rust.
3. prw is built beside the old app: no Python caller switches to it, no fallback, no matching of the old words, log
   lines, exit codes or JSON beyond what the page reads; its own empty pr-watch.db, nothing imported.
4. The switch is one step, after a read-only parallel run that agrees with the old app.
5. The page and the Swift app stay; prw serve serves them; htmx and Tauri come after the switch.

Still true from "The Rust plan's choices" (2026-10-29, "all your picks"): only prw opens pr-watch.db; logs through
tracing, not tracing-appender; Windows and Linux on the private github.com copy (the Windows PC as its self-hosted
runner, Linux in Docker on this Mac); macOS installers at every release, Windows and Linux once a day and on the maintainer's word;
the dev tools stay on this Mac (WSL2 when the maintainer builds from Windows); the weight budget raised for htmx (after the
switch); live sessions capped by a setting, 4 by default; the state folder `%USERPROFILE%\.pr-watch` on Windows,
`~/.pr-watch` on macOS and Linux.

Changed by the evening's choice:
- Step 4 part 0 as two items (0a, 0b): now rust-ground and rust-door.
- prw required from the first piece: now prw is the app from the switch on; before it, nothing needs it.
- The bugs lane's four table items before the first piece: no longer; their rules are in these items, and
  session-owner-one-record is in rust-sessions.
- A Windows and Linux preview after piece 35: now `prw serve --read-only` runs on any system in a browser from
  rust-trial on; a live run there comes after the switch.
- The door's log-only phase and its 3 clean days: prw refuses from its first item; the trial's report lists what it
  refuses.

## Questions

Q1. Four new crates: reqwest with rustls (Jira and the usage read over HTTPS), jiff (local time for the working hours),
qrcode (the phone's code) and sha2 (an update's SHA-256). My pick: yes to all four, time-tested and small. Else: port
bin/phone/qr.py, and hand-written SHA-256 and time zones (more code, less tested).

Q2. The trial's bar: three working days in a row with nothing old only, prw only or refused. My pick: three days.
Else: a week.

Q3. `prw trial start` writes a LaunchAgent on this Mac: macOS-only code that goes with the trial. My pick: yes. Else:
you start `prw serve --read-only` by hand each day.

Q4. First sight: your own PRs' heads at prw's first check count as reviewed. My pick: yes, no burst of private reviews
at the switch. Else: each open PR of yours gets one private review then.
