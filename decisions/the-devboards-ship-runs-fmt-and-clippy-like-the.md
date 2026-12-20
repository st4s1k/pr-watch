---
name: the-devboards-ship-runs-fmt-and-clippy-like-the
date: 2026-11-23
section: how-we-build
state: in force
---

# The devboard's ship runs fmt and clippy like the app's

A commit that changes a Rust or Cargo file of the devboard (`dev/board-window/`) ships only when fmt and clippy pass there.
The same holds for the ticket board's crate (`dev/ticketboard/crates/ticketboard/`). The commands are `cargo fmt --check` and
`cargo clippy --all-targets -- -D warnings`, as for `crates/`. Both crates sit outside the workspace. So the ship's cargo step ran
neither. The default rustfmt and clippy rules apply, with no config file for the devboard.
Follows "PR Watch's backend is rebuilt in Rust beside the old app and switched in one go", whose Then of 2026-10-29 says a Rust item ships when cargo
fmt, clippy and its tests pass on this Mac.
Why: the maintainer, 2026-11-23, answered "Yes (Recommended)" to "[slop-video-1] Should the devboard's ship run fmt and clippy
the way the app's ship does, with a cleanup part first if there's a big backlog?" (`dev/topics/slop-video.md`, "## Dig", option
D). The devboard is 65,110 source lines, 31 % of the Rust. Measured the same day: `cargo fmt --check` there shows 11,106 hunks
in 647 of 684 files, and clippy shows 77 warnings. So the item has a cleanup part first, and the check turns on after it.

Then (2026-11-30) clippy runs through one gate, `prw-dev run lints`, for the app, the devboard and the ticket board. It
fails on a warning that the folder's `clippy_baseline.json` does not count, and on a baseline that grows. With no such
file, every warning fails. This replaces "with no config file for the devboard": the devboard may have a `clippy.toml`.
Why: the maintainer, 2026-11-30, confirmed the item "Strict clippy lints: new code adds none, and a baseline of the old ones
only shrinks". The strict lints need old warnings to wait in a baseline while new code is held to them.

Then (2026-12-05): the last baseline warning went, and the three baseline files went with it. `prw-dev run lints` fails on
every warning, with `unwrap_used` and `expect_used` allowed only under `tests/`.

Then (2026-12-17, topic what-keeps-bad-code-out): the cloud check allows both lints on every target, so a guard test counts
them in shipped files. No change may add one.
Why: the cloud covers the commit, so no Mac clippy refused an unwrap.
