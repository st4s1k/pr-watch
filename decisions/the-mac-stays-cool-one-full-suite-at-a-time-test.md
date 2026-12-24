---
name: the-mac-stays-cool-one-full-suite-at-a-time-test
date: 2026-09-26
section: how-we-build
state: in force
---

# The Mac stays cool: one full suite at a time, `TEST_JOBS=4`, four runners, the utility class (`taskpolicy -c utility`), ticket sessions first (2026-09-26; numbers read 2026-10-27; Rust 2026-11-02).

At most one full `tests/run.sh` at a time, which is the
tests job. A release is tested on its changed files, and the full suite runs nightly. Four runners build side by side.
They are app, bugs, tools and tests (the lanes in dev/state/sessions.json), and there is no fifth. Builders run only
the test they wrote (features) or none (bug and tools builds). The tests runner runs one test file at most,
`TEST_JOBS=4 nice -n 10 tests/run.sh <module>`. Its load guard held it idle and was deleted 2026-10-22, and `load:
200` in sessions.json keeps it off. Full runs and module runs use `TEST_JOBS=4`, never the CPU-minus-one default of 9
jobs. The runners start under `nice -n 10` (dev/runner/ts/control.ts). Ticket sessions go first. The dev runners hold,
and the tests job stops its suite, while a ticket session waits for the Mac (`prw mac-waits`). Tell build and merge
agents the same. Check `uptime` before another heavy job. Why: 2026-09-26 four builds and two merge agents each ran
the full suite (9 jobs). The load reached about 290 on 10 cores, and the maintainer asked why the MacBook's fan was
running. 2026-09-29 the maintainer chose 6 ("faster suite"). 2026-10-04 at 6 jobs the load was 50-70, Chrome timed
out, every full run failed and the night shipped nothing. Then "yes" to 4. `nice -n 10` since 2026-10-03 because a
suite at full load made the installed dashboard's 20 s GitHub read take 5 min ("I get this often"). 2026-10-21, a
fourth runner for the tests job's failing tests ("to run in parallel, and not pile up") and "ticket flow never waits
on the dev pipeline".
Rust (2026-11-02): the same rule for cargo. One full Rust test run at a time on this Mac, prw's and the devboard's
alike. The checks take one lock for their test steps and wait for it. Builders run only the tests they wrote, and a
fix session only the failing test, never the full suite (cargo-tests-one-at-a-time). Why: on 2026-11-02, 7 of 9 Rust
checks failed, each on a different test. Meanwhile the Rust builder, the Rust check and the devboard builder ran cargo
test at once. A green run took 2.5 min, failed ones up to 11 min. On the 2026-11-02 quiz, the maintainer picked one suite at a time.
Then (2026-11-03, 23:21): the Rust lane gets a second builder, a fifth runner. Checks still take the one test lock in
turn, and every other lane keeps one builder (tools item rust-lane-two-builders). Why: a Rust build takes a median 31
min. Its check takes 19 min, of which about 6 min is work and the rest the wait for the lock. 67 Rust items waited
(dev/topics/parallel-in-lane.md). Two builders ship about 1.6 times the items. On running checks in parallel, the maintainer picked option A. One check at a time first. Two checks at once with half the test threads each is for later,
after a day of the Mac's load.
Then (2026-11-14 22:04, add-builder-button). Any build lane runs any count of builders. The maintainer sets the
count with Add builder and Remove builder on the lane's row, which shows the count between them. Tools stays at one
builder. Its row draws the pair greyed, and the hover says "The Tools lane builds one item at a time." A Later item
asks whether Tools should run more. Why: the maintainer picked any lane, any count on 2026-11-08, but the build left
Tools out and the row gave no reason. Tools runs its own loop in one worktree, and the load was 149 on 10 cores at
21:43.
Then (2026-12-02, workers-stepper). This replaces the Tools rule of 2026-11-14 22:04. Any lane, Tools too, runs any count of workers. Every lane's row has one "Workers − n +" stepper. Plus adds a worker and starts it when the lane runs, minus removes one, off at one worker. Why: on 2026-11-22, the maintainer still wanted multi-worker Tools without a disabled add-builder button. Two Tools workers each build their own item in their own worktree; landings keep the one land lock and checks keep the one test lock. On 2026-11-22, the maintainer approved renaming builders to workers everywhere, including `sessions.json` and state files. Then one switch replaces the old setting and deletes it.

Then (2026-12-22): the Tools lane lands through the same ship as the other lanes, and its own land lock is gone. The merge train and the one landing turn keep its workers in line. Why: two ways to land meant that a fix of one was missed in the other.

Also (2026-12-01). A wait for the Mac never stops a cargo build already running. The runners only hold new starts. Why: at 14:15 a ticket session waited over 6 min while dev builds ran with load about 185. The maintainer asked that running builds go on.

Then (2026-12-03, mac-load-1). The Rust checks' nextest runs at 4 test threads by its config, `test-threads = 4` in both `.config/nextest.toml` files, for every check. The tests job and the failed-test rerun keep their own 4. Why: the dev chat's dig found each check on all 10 cores, because no call passed `--test-threads`. One suite alone gave load 65 to 68, and two at once with a compile on top gave 150. The maintainer approved.

Then (2026-12-03, compile-cache). The tools workers (`tools`, `tools-N`) build in one shared target folder on the builds disk, `tools-shared`, not one each. sccache was measured and not kept. Why: one commit, three workers compiling at once from empty. sccache took 208 s at load 97. The shared target took 150 s at load 36. Alone, a cold compile took 112 s. sccache took 131 s, then 95 s for a second worker. The shared target took 113 s, then 54 s. Cargo's lock makes the workers compile one after the other, and that keeps the load low. Both share only dependencies; the workspace crates build again.

Then (2026-12-04, own-target). The tools workers build in their own twins again, one per work folder. Why: early on 2026-12-04 a fix session parked because its check ran another worker's test binaries in the shared folder. The maintainer approved giving each tools worker its own build folder.

Then (2026-12-17 15:02, dev chat, topic hunt-speed-and-stability): `nice -n 10` does nothing on this Mac (macOS 27.2, Apple silicon), so every build since 2026-10-03 ran at the priority of the maintainer's PR Watch, whose check rounds went from 26 s to 90 s under load. The `nice` word in this title no longer counts. The rule is the utility class (`taskpolicy -c utility`). Measured by the chat, `ps -M`: a plain start is PRI 31, `nice -n 10` 30 to 31, `nice -n 20` 31, `taskpolicy -c utility` 20, `taskpolicy -b` 4 (efficiency cores only, too slow). A normal program's fixed work (0.47 to 0.72 s alone) beside 10 busy loops, 6 runs each: loops at `nice -n 10` 1.03 to 3.69 s, loops in the utility class 0.57 to 0.81 s. It is set in one place: the config `prw-dev run setup board` writes in the work folder (`.cargo/config.toml`). The compiler wrapper starts every rustc under `/usr/sbin/taskpolicy -c utility` (linker included) and runs it as it is when that file is missing. A `target.aarch64-apple-darwin` runner does the same for test binaries (cargo test, cargo run, nextest). Long starts of ours (runner loops, the watchdog's sessions) use the one constant `UTILITY` (`program.rs`). Cargo's build scripts run from cargo itself, so they keep the class of the cargo that starts them.

Then (2026-12-17 18:30, the dev chat added it): `taskpolicy` is a protected system program and drops every `DYLD_*` variable, and cargo hands the toolchain's library folder to the compiler's helpers in `DYLD_FALLBACK_LIBRARY_PATH`, so `rust-objcopy` could not load its library, a release program stayed unstripped and `bin/build-app.sh` refused it for holding a home folder path (v1.443.0 failed three times). The wrapper now starts `taskpolicy -c utility /usr/bin/env DYLD_...=... <compiler>` when any `DYLD_*` variable is set.
