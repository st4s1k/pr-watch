Built in 2 parts: 1 the cleanup; 2 the check.

Part 1 must ship before part 2. With the check on first, every devboard commit would fail it.

Why. The devboard is `dev/board-window/`. Its 65,110 source lines are 31 % of the Rust. It ships with no fmt and no clippy. `ship/cargo.rs` starts them only for `crates/` and the root Cargo files. The devboard is outside the workspace. The ship's rule since 2026-10-29 is that a Rust item passes fmt, clippy and its tests (DECISIONS "PR Watch's backend is rebuilt in Rust beside the old app and switched in one go", its Then of 2026-10-29). The devboard never got that rule. On 2026-11-23 the maintainer said yes to it in the slop-video quiz (`dev/topics/slop-video.md`, "## Dig", option D).

The backlog, measured on 2026-11-23 on main (`nice -n 10`, once):
- `cargo fmt --check` in `dev/board-window`: 11,106 hunks in 647 of 684 `.rs` files. The code was never run through rustfmt. A fix removes 19,396 lines and adds 89,938. A `max_width` of 160 with `use_small_heuristics = "Max"` still leaves 3,498 hunks in 481 files, so a config does not shrink it.
- `cargo clippy --all-targets -- -D warnings`: 77 warnings in about 54 files, across the lib, its tests and the test binaries. The most common are `sort_by_key` (6), `type_complexity` (5), octal-looking escapes (5), `assert_eq!` with a literal bool (3), and unused imports (4). Two use the deprecated `egui::Id::new`. Two functions have 8 arguments.
- The app: `cargo fmt --check` at the root passes with no config.
- The ticket board's crate, `dev/ticketboard/crates/ticketboard` (also outside the workspace, 0 hunks, 0 warnings), passes both. The mockup `dev/mockups/mockup-app` is never shipped, so it stays out.
- `#[allow(` lines: 107 across the Rust, 75 outside test folders. 65 are `disallowed_methods`, 24 `dead_code`, 12 `too_many_arguments`, 4 `unused_imports`, 2 `enum_variant_names`. The 65 are mostly in `crates/` and name their owner item. "Each type is tested alone, its parts come in through traits and its test mocks them" takes the 32 strays to 0. 11 of the 75 are in `dev/`.

What you'll see: no mockup, a tools item. After part 1, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass in `dev/board-window`. After part 2, a devboard commit that is not formatted, or has a clippy warning, fails the ship. The queue log says "fails cargo: fmt" or "fails cargo: clippy", as for an app commit. A new `#[allow(` line fails the shape test and names its place.

What happens by itself: a commit that changes a Rust or Cargo file of the devboard runs fmt and clippy of the devboard. The same holds for the ticket board's crate. They run in the ship's cargo step, before the tests. The first failing step goes to a fix session, as for `crates/`. A commit that changes neither runs neither. A commit that changes only `crates/` does not run the devboard's.

Part 1. Clean the backlog (the devboard's own code, no change in what it does).
- First commit: `cargo fmt` in `dev/board-window` and nothing else, so the diff is formatting only. It is huge and mechanical. It touches 647 files, so a build in another lane that edits the devboard meanwhile may conflict. The builder pushes this commit first and says so in the commit text. A conflicting build rebases and runs `cargo fmt` on its side.
- Second commit: the 77 clippy warnings, fixed in the code. Fix the cause. Add no `#[allow(` to silence one, except where clippy is wrong, and then a line says why. A warning on a test file is fixed in the test file.
- Done when `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass in `dev/board-window`, and the devboard's nextest runs the same tests as before with the same results. The shape test (`each_crate_holds_its_baseline`) and the UI rule test still pass. Rustfmt changes no counts they read, and a count that falls is lowered in the baseline in the same commit.
- No `rustfmt.toml`, no `#[rustfmt::skip]`, no `clippy.toml` for the devboard. The app has none, and the default is the rule.

Part 2. The ship runs both, and a count holds the allows.
- `dev/board-window/src/ship/cargo.rs` gets the two steps for the two crates. Least code: reuse the `FREE` steps with `--manifest-path <crate>/Cargo.toml`, since cargo runs from the repo root, and pick the crates from the commit's changed files. `Cargo::check`'s "guard only" branch today runs just the guard for a commit of `dev/board-window/src/`. It now also runs the free steps of the crate it touches. The step names stay `fmt` and `clippy`, and the log line names the crate. The replay check in `push.rs` (`Cargo::free`) runs the same steps when the replayed commits change those files. The builder reads `Process::own_env` for the fix folder's target folder. The commit says how long a cold clippy of the devboard took, which the log shows as `took ...`.
- The allow count. The shape test's baseline is `crates/prw/tests/testsuite/code_shape.json`, one count per crate that only falls. It gets one more count, `allow_lines`. It counts the lines with `#[allow(` or `#![allow(` in a crate's source, outside test folders. The devboard's `src` counts under its key `board-window`. The baseline is set to the numbers after part 1. A new allow fails the test with its file and line. Lowering one lowers the baseline in the same commit. This is the dev chat's pick under the maintainer's "keep it simple". No check holds the allow lines today, and 24 of the 107 hide dead code. One count in the existing test is the least code. It follows DECISIONS "The architecture check is never raised".
- Tests first, each seen failing, each type alone with its parts mocked through the `ShipWorld` fake:
  - A commit that changes `dev/board-window/src/x.rs` runs the guard, then fmt and clippy of `dev/board-window`, and none of the ticket board's.
  - A commit that changes `dev/ticketboard/crates/ticketboard/src/y.rs` runs fmt and clippy of that crate only.
  - A failing devboard fmt ends the check with `fmt` as the failing step, and clippy does not run.
  - A commit that changes only `crates/` or only a doc runs none of the devboard's steps.
  - The shape test fails on a new `#[allow(` line in a crate and in the devboard's `src`, and names its place.
- A decision file holds the rule (DECISIONS "The devboard's ship runs fmt and clippy like the app's", 2026-11-23). The builder changes no decision.
- `docs/development/dev-tools.md` gets one line on what the ship's cargo step runs for the devboard. The comment on top of `ship/cargo.rs` says it, since it now says the opposite.

Follows: DECISIONS "The devboard's ship runs fmt and clippy like the app's"
Follows: DECISIONS "PR Watch's backend is rebuilt in Rust beside the old app and switched in one go", its Then of 2026-10-29
Topic: dev/topics/slop-video.md
