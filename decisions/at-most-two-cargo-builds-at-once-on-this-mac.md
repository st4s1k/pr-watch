---
name: at-most-two-cargo-builds-at-once-on-this-mac
date: 2026-11-24
section: how-we-build
state: in force
---

# At most two cargo builds at once on this Mac

The one cargo lock is two slots: `~/.cargo/prw-test.lock` and `~/.cargo/prw-test.lock.2`. A build takes whichever
is free and waits when both are held, saying "waits for the cargo lock" in queue.log and the check's log, with who holds
it and since when. `LockWorld::hold_any` (`dev/board-window/src/ship/hold.rs`) is the one place that takes it. It covers
the ship's fmt, clippy and tests, the push replay's fmt and clippy, the tests job's release suite, the release cut,
the tools check, `linux-test`, a build's recheck and the window part of `prw-dev run check`. A command that
`Process::own_env` prepares says its caller holds a slot (`PRW_CARGO_SLOT_HELD`), so a check inside a check takes no
second one.

A cargo run by hand in a build session is not wrapped; only `prw-dev run check` waits.

The debug info stays at `debug = 0`, already below line tables, so `[profile.dev]` did not change (see "Rust builds here
carry no debug info").

Why: on 2026-11-24 at 17:37 swap held 59 GB with several work folders building and linking Rust at once, each rustc
or linker at 1 to 3 GB. The dev chat added this on 2026-11-24.
