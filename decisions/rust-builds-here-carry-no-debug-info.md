---
name: rust-builds-here-carry-no-debug-info
date: 2026-11-05
section: how-we-build
state: in force
---

# Rust builds here carry no debug info (2026-11-05).

`Cargo.toml` and `dev/board-window/Cargo.toml` set
`[profile.dev] debug = 0`, and the test profile follows. On macOS, debug info leaves one `.o` file per code unit, and
cargo never deletes the old ones. The fix folder's `deps` held 870,634 files from 1,774 builds. Each of the 31 doctest
runs read all of them, so doctests took 17 of the check's 42 minutes. A panic still names its file and line. Only
`RUST_BACKTRACE` frames lose them, and the checks read panic lines. The dig in `dev/topics/rust-item-folds.md` has the
measurements.
