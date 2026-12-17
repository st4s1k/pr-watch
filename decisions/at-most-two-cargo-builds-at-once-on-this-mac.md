---
name: at-most-two-cargo-builds-at-once-on-this-mac
date: 2026-11-24
section: how-we-build
state: in force
---

# At most two cargo checks at once on this Mac, and builds share one number of compilers (2026-12-17)

The one cargo lock is two slots: `~/.cargo/prw-test.lock` and `~/.cargo/prw-test.lock.2`. A build takes whichever
is free and waits when both are held, saying "waits for the cargo lock" in queue.log and the check's log, with who holds
it and since when. `LockWorld::hold_any` (`dev/board-window/src/ship/hold.rs`) is the one place that takes it. It covers
the ship's fmt, clippy and tests, the push replay's fmt and clippy, the tests job's release suite, the release cut,
the tools check, `linux-test`, a build's recheck and the window part of `prw-dev run check`. A command that
`Process::own_env` prepares says its caller holds a slot (`PRW_CARGO_SLOT_HELD`), so a check inside a check takes no
second one.

A cargo run by hand in a build session takes no check slot; only `prw-dev run check` waits. Its compilers are limited since 2026-12-17 (see the last Then).

Was: At most two cargo builds at once on this Mac

The debug info stays at `debug = 0`, already below line tables, so `[profile.dev]` did not change (see "Rust builds here
carry no debug info").

Why: on 2026-11-24 at 17:37 swap held 59 GB with several work folders building and linking Rust at once, each rustc
or linker at 1 to 3 GB. The dev chat added this on 2026-11-24.

Then (2026-12-08 23:08, topic dev-speed): a cloud session that builds an App bugs or Refactor item also runs the item's full check. It runs the same cargo steps as the ship on the Mac. The ship then takes the cloud's green result for the same tree. On the Mac it runs only the replay over main and its short second check in a slot. A test that needs macOS does not run in the cloud, and the release suite on the Mac runs it. The other lanes follow when these two run well. Why: on 2026-12-08 an item waited 67 minutes for a slot and then held it for 41. Cloud checks make the two slots go about 15 times further. The maintainer said "ok your pick" to the dev chat's pick.

Then (2026-12-10, topic ship-lock-waits): off-Mac Linux checks no longer depend on the Claude subscription. Ready commits or the merge-train tip push to a CI branch and run on Linux with a pinned toolchain matching the Mac (1.99.1). Every lane trusts a green tree check without taking a Mac cargo slot. Why: zero of 14 ships used cloud checks when Antigravity ran first. The maintainer picked off-Mac Linux checks in quiz [speed-1].

Then (2026-12-17, dev chat, topic hunt-speed-and-stability): every build under the hand worktrees' folder (`../pr-watch-work.noindex`, so the lane and hand worktrees) shares one number of compilers. Cargo's `build.rustc-wrapper` there is `~/.pr-watch-dev/bin/prw-cargo-slot` (`dev/cargo-slot`, a crate of its own with no dependency). It takes one of N lock files in `~/.cargo/prw-rustc-slots/`, runs rustc as its own process with the lock file as rustc's stdin, so the lock is held until rustc ends, also by kill -9, and the exit code, output and signals are rustc's own. N = half the cores in mode normal, all cores in mode away, read at each start from `~/.pr-watch/dev-mode.json`; a missing file means half (`Slots::count_for`, the one place of the numbers). A call that only asks (`-vV`, `--print ...`, `- --crate-name ___`) passes without a slot. All slots taken: it looks again after 20 to 100 ms; a wait never fails a build. `prw-dev run setup board` builds the program, copies it to `~/.pr-watch-dev/bin` (no sweep empties it), writes `../pr-watch-work.noindex/.cargo/config.toml` and takes the stopgap `jobs = 1` out; `prw-dev run health` says when the config names a program that is gone. The post-merge release build in the main checkout gets it through `RUSTC_WRAPPER`. Never in the repo's own `.cargo/config.toml`: other people build this repo. The two check slots stay as they are; the compiler slots are the second, finer limit under them. Downside: a build that runs beside others takes longer, and a build that runs alone on a Mac in mode normal uses half the cores. Why: 2026-12-17 13:38 to 14:05 about 9 cargo runs went at once (hand builds, lane sessions, ship checks): load 157 on 10 cores, 8.7 GB swap, and PR Watch's own check took 338 s and 493 s (normal 30 s). A cargo run by hand was not wrapped by the two check slots.

Then (2026-12-17 14:42, dev chat): every session the watchdog starts in tmux (a release cut, the optimizer, the refactor finder, the docs sweep, a linux test) starts with `/usr/sbin/taskpolicy -c utility caffeinate -i`, as the runners do, one shared constant (`UTILITY` in `program.rs`). A tmux server starts its sessions itself, so they did not get the watchdog's class: a release cut ran at nice 0 and doubled the check rounds of the maintainer's PR Watch (26 s to 50 s).

Then (2026-12-17 16:00, dev chat, topic hunt-speed-and-stability): the cloud check runs as six jobs side by side, and a second short check after a replay over main runs there too, not in a Mac slot. Before, a green check took 17 to 18 minutes and every ship waited for it in turn. Now each job ends within 5.5 minutes when its cache is there. Without a cache the check takes 14 to 18 minutes, once per branch after a change of the dependencies or the toolchain, until the nightly run on main has saved the new set. The same tests run: 6,204 in two parts plus 93 guard and 8 rules tests for the app, 3,485 in two parts for the board. Dependencies are built with `opt-level = 1`: on one runner the board's tests took 411 s with level 1, 584 s with none, 511 s with level 2 and 545 s with level 3, and the higher levels also build longer. A red check waits for every job and names all failed tests, so one fix session sees them all. Downside: a red answer comes a few minutes later than when the first failed job ended the run.

Then (2026-12-18, topic hunt-speed-and-stability): the second short check after a replay is gone, and so is its branch `ci/check/replay`. A commit that lands after main moved by code gets the full check of its own sha, in the cloud under the landing lock; when the cloud is away, this Mac runs the full cargo steps once, in a slot. A move of docs or queue files only carries the earlier green over. The dev chat added this. Why: on 2026-12-17 main went red in one test, because the change had a green full check on an older base and only the short check ran on what landed. Cost, measured on GitHub runs of that day: the short check took 5.7 minutes in the middle, the full check of one change 8.0, so about 2 minutes more for a landing whose main moved.
