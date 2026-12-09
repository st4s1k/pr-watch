# Replayable simulation runs: what they would cost

A read-only study, 2026-11-26, on base `bc0002a2f`. Tool facts were read that day. Log counts cover `queue.log` from
2026-11-19 to 2026-11-26 14:21.

**Answer first: no, do not build it now.** The queued refactor "Each type is tested alone" removes most of the same
failures. It also builds most of what a simulation would need.

## 1. Tools

| Tool | What it simulates | Our tokio app that starts programs | Alive and used | Cost to adopt |
|---|---|---|---|---|
| turmoil 0.7.2 | Network between hosts on one thread. Tokio's paused clock. A file system behind `unstable-fs`. No programs. | Poor. Our checks use `std` threads and blocking calls. `gh` stays a real process. | Pushed 2026-11-25, 1,318 stars, 0.85 M downloads in 90 days. | Swap `tokio::net` imports. Make Jira calls async. |
| madsim 0.2.34 | Network, tokio tasks, randomness and `std` time, by replacing libc calls. Its tokio passes `fs` and `process` through. Forbids new system threads. | Poor. `thread::scope` in our reads would fail, and programs run for real. | Last push 2026-02-16, 1,193 stars, 1.6 M downloads in 90 days. | Patched crates and `--cfg madsim` builds. |
| shuttle 0.9.10 | Order of threads and tasks, random, with a replayable schedule. No network or files. Timeouts are forced by hand. | Poor. Our races cross processes, and Shuttle sees one. | Pushed 2026-11-24, 1,125 stars, 2.8 M downloads in 90 days. | Swap `std::sync`, `thread` and tokio for its wrappers. |
| loom 0.7.3 | Every order of atomics and locks in a very small test. | No. It is for lock-free types, and we write none. | Pushed 2026-11-08, 2,891 stars, 21.9 M downloads in 90 days. | `--cfg loom` and its own types. |
| Our clock and fakes | Fixed time by `PRW_NOW`, a scale by `PRW_TIME_SCALE`, fake programs and a fake Jira. | Yes, today. But each fake runs on its own, in its own order. | Ours. | None. No seed and no replay. |

Sources: [turmoil](https://github.com/tokio-rs/turmoil), [madsim](https://github.com/madsim-rs/madsim),
[shuttle](https://github.com/awslabs/shuttle), [loom](https://github.com/tokio-rs/loom), and crates.io.

**Pick: none of the four.** They control threads and sockets inside one process. Our order problems are between
processes: a session's hook, a `prw` word, the server, GitHub's answer.

If we ever build it, use [proptest-state-machine](https://github.com/proptest-rs/proptest) 0.9.0 over our own fakes.
It makes event sequences from a seed, replays them and shrinks them. It was updated 2026-10-10, with 1.2 M downloads
in 90 days. `proptest` is already named by the queued cut-answer item.

## 2. Seams today

Counts are for `crates/`, without test folders and the test kit.

| Outside world | What exists | What is still direct |
|---|---|---|
| Clock | No `Clock` type. Functions in `crates/core/src/clock.rs:11` (`now`), `:48` (`real`), `:53` (`begin`). `now` reads `PRW_NOW`. `:61` reads `PRW_TIME_SCALE`. | 148 `clock::now()` calls. 38 `Instant::now` and 4 `SystemTime::now`. 28 sleeps. |
| Network | Jira is `reqwest` in `crates/core/src/jira.rs:111`, with its client at `:150`. GitHub goes through the `gh` program (`crates/core/src/gh.rs:17`). | 3 files use `reqwest`: `jira.rs`, `claudenet.rs`, `plan.rs`. No trait for GitHub or Jira. |
| GitHub | The `Github` struct, `crates/core/src/github.rs:40`. | 68 `Github::find()`, 39 `Git::find()`, 15 `Jira::open(`. |
| Programs | Trait `Programs`, `crates/core/src/programs/programs.rs:7`, with `HostPrograms` (`host.rs:36`) and a mock. It only finds and installs. Programs run through `crates/core/src/process.rs:56`. | 35 `Command::new`: 19 in core, 16 outside it. Only `install` takes `&dyn Programs`. |
| File system | No seam. Tests use temp folders. | 369 file calls in 115 files. |
| Database | SQLite, opened in `crates/core/src/store.rs:140`. Tests use a real one. | No seam needed. |
| Threads and tasks | Tokio is in `core`, `serve`, `loop` and `testkit`. The check reads with `thread::scope` (`crates/features/pr/src/read/mod.rs:55`, `mainred/mod.rs:68`). | The check itself is blocking code, not tokio. |
| Fakes | `FakeJira` (`crates/testkit/src/jira.rs:24`) is a real TCP server. Fake programs are in `crates/testkit/src/bin/`. `build_fakes` (`sandbox.rs:345`) compiles them. | `fake-tty` runs hooks and `prw event` as separate processes, with no fixed order. |

`crates/clippy.toml:5-10` bans the direct calls. 77 lines allow them again (54 outside tests), in 70 files. The item
said 71. The clippy reason names `app-root`, but that item added no `Clock`, and no queued item has that name now.

## 3. What must change

| Seam | Change | Files | Who builds it |
|---|---|---|---|
| Clock | A `Clock` trait (now, sleep), handed in. No `std::env` reads in a step. | `core/src/clock.rs`, `Ctx`, the 148 callers | Part 2 of "tested alone" does long-running types only. The rest is new. |
| Network door | Traits for GitHub (`GitHost`, `PrWrites`, `Branches`, `Account`) and Jira (`Tracker`). | `core/src/github.rs`, `core/src/jira.rs`, `features/jira` | Parts 3 and 8. |
| git and programs | A `Git` trait. Each stray `Command::new` becomes a typed method behind `Programs`. | `core/src/git.rs`, `core/src/programs/` | Parts 5 and 7. |
| Sessions and notices | `Sessions`, `ClaudeLink` and `Notifier` traits. | `core/src/session/`, `features/sessions` | Parts 2 and 9. |
| One place that builds them | `App` builds each adapter once. The runner can then call a word's code in process, over fakes. | `prw/src/app.rs`, `prw/src/*words.rs` | Part 15. |
| File system | No seam. Each run gets a real temp folder and a real SQLite file. | none | none |
| Fake world | One model of GitHub, Jira, git and sessions, which keeps state and implements the traits. | `testkit/src/world/` (new) | New. |
| Seed and runner | The seed picks the next event. Events: a check, a session word, a changed answer, a cut or lost answer, time, a restart. | `testkit/src/replay.rs` (new), one test program | New. |
| Rules to check | No second post. No write over an ended session. No state without a next mover. | the same test program | New. |

There is no single network door. The Jira and GitHub traits are the door for a run. `claudenet.rs` and `plan.rs`
also call the network, and no queued part gives them a trait. New item 2 does that if a run reaches them.

The check's two `thread::scope` reads must run in a fixed order inside a run. Otherwise one seed gives two results.

## 4. Size

Already queued, and doing part of it:

| Queued item | Lane | Size | What it gives |
|---|---|---|---|
| Each type is tested alone (`item-each-type-is-tested-alone`) | refactor | XL, 15 parts, 1 built | Almost every seam above. |
| A model check walks every path of the state tables (`item-a-test-that-walks-every`) | tests | M | Stuck states and clashing rows, with no run of the app. |
| A property test for cut answers (`item-a-property-test-proptest-crate`) | tests | see item | Cut and partial GitHub and Jira answers. |
| The update's lock is an OS file lock (`item-the-update-swaps-lock-becomes`) | bugs | S | Removes one known race. |

New items, in build order, only after parts 2, 3, 5, 7, 8, 9 and 15:

| # | New item | Size |
|---|---|---|
| 1 | The rest of the clock. Every step takes its time from the `Clock` it was given. | M |
| 2 | The fake world over the traits. | L |
| 3 | The seed, the runner and the rules, for the review pass only. Replay by seed. | M |
| 4 | Grow the runner to merge, rebase, fix and tickets. | L |

A rough price, from this week's log, counting every session of an item. A median M cost 2.2 M units (3 items). A
median L cost 12.6 M units (2 items). The four items would then cost about 30 M units. The sample is very small, so read it as "tens of millions".

## 5. What it catches

The tests lane ran 27 sessions on timing or flaky failures. They cost 2.75 M units, plus 0.54 M Antigravity tokens (3 of them).

| Cause | Sessions | Cost | Would a seed replay it? | Does "tested alone" remove it? |
|---|---|---|---|---|
| A fake session's hook landed late (`7f6f091b`, `8e8c00ac`, `4ac859b9`, `90295af8`) | 11 | 1.26 M + 285 k | Yes | Mostly yes: a unit test starts no process. |
| A server or watcher thread was not ready (`970caa7d`, `58e8e405`, `f20fe2a4`) | 3 | 0.27 M | Only with the server in the run | Partly |
| Page tests with fixed sleeps (`da3cb0ae`, `71c191c5`, `66ac34ac`) | 4 | 0.34 M | No: a browser | No. They go with the old pages. |
| Shared files, process list, list order (`bc43d36c`, `8ea6a0f6`, `0b5b19dc`) | 3 | 0.17 M + 251 k | No, except `0b5b19dc` | Partly |
| No flake found. Two of these were a full disk. | 6 | 0.71 M | No | Partly |

A failed check that passes alone is not in this table. It reruns tests and uses no agent.

Real app faults a seed could have found:

| Fault | Cost seen | Note |
|---|---|---|
| A late hook wrote `working` over an ended session (`90295af8`) | 0.15 M | Found by a flaky test. |
| A session that ends between the read and `resume` can start again (`features/sessions/src/event.rs:159`) | none yet | That commit's message says it is still open. |
| A cut Jira answer showed as an error, twice (`bf6b5a2fc`, `c01a2fa78`) | 2 sessions, 0.20 M | The queued property test covers this class. |
| A pass end could post twice or lose its lock (`5106c9ead`) | not in this log | A restart mid-pass is a plain seed event. |
| A ticket stayed a week in PR open over one lost "done" (API-4664) | not in this log | Already fixed: each check sends the whole picture. |

What it would not catch:

- The dev tools and the runner (`prw-dev`). They are outside `crates/`. They hold 222 of the
  304 lines in the flaky log, mostly its `live` and `pressheld` tests.
- Drawing delay and look in the window, such as `window-shows-state-late`.
- A fake that is wrong about GitHub, Jira, git or Claude. The seed then replays a wrong world.
- A busy Mac, a full disk, real tmux, launchctl and two real processes on one SQLite file.
- A logic fault that happens in every order, such as the fix session that blocked its own rebase (`bb1e2d117`). A rule
  finds it only if someone wrote that rule.

## 6. Recommendation

**No.** Look again when part 15 of "Each type is tested alone" ships and counts the flaky fixes.

- Costs: about four new items (M, L, M, L), tens of millions of units, after the refactor.
- Saves: at most about 1.5 M units a week, the two top rows of section 5. The refactor takes much of that.
- Queue first: nothing new. Build "tested alone" sooner; its parts 9 and 12 cover sessions and reviews.
