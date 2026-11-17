---
name: pr-watchs-backend-is-rebuilt-in-rust-beside-the
date: 2026-10-13
section: how-we-build
state: in force
---

# PR Watch's backend is rebuilt in Rust beside the old app and switched in one go; every part becomes a `prw` subcommand (2026-10-29; one piece at a time until that evening).

The maintainer's word reopens "PR Watch stays
Python" (2026-10-13) and ends the `prw` trial (2026-10-19). The backend moves to Rust. A lane of its own moves one
piece per item. The lane is `rust`, with its queue folder, runner and dev board card, and a quarter of each week. A
piece is one of the 33 `pr-watch-ctl.sh` commands, one of about 60 dashboard routes, a step of the check, or the state
machine. The piece becomes a subcommand of the one binary `prw` (`crates/`). Its Python caller switches to it, and the
Python code goes in the same item, so the app works after every item. Each item first writes a test that drives the
piece from outside and passes on the Python. The Rust must then pass it. Its spec is its DECISIONS entries and docs,
with the Python as reference. The Rust keeps docs/development/architecture.md's layers (core adapters with stand-ins for tests,
features, the top that wires). It keeps the test rules too (no cap, coverage aims at 100 %). States and events are
enums the compiler checks case by case. New big parts are written in Rust from the start. First comes the state
machine and its SQLite store (the spec's step 4, moved out of Bugs into the lane). Fixes users need now stay in Python
while their piece is Python. The window (Swift) and the page (dashboard JS) stay. The stack agreed on 2026-10-13 for
them (Tauri, the page in Preact TSX built by Vite) is decided when the backend is done.
Then (2026-10-29, later that night): decided now, Windows and Linux too, so the window moves to Tauri ("PR Watch runs
on Windows, Linux and macOS").
Cargo is called by its path (`$HOME/.cargo/bin/cargo`, as bin/build-app.sh does), never through PATH.

Why: the maintainer, 2026-10-29: "I imagine migrating the backend to rust will consume all the usage in the
world... I love rust though". Next, "consider a plain rewrite, given that many decisions re already recorded, and also
another queue in QUEUES that gradually migrates the app, working with binaries instead of python", then "yes to all
four" (a migration lane instead of a plain rewrite; step 4 written in Rust; a quarter of each week; Rust installed).
And "rust has channels and cool enums, and Arc<Mutex<T> and shit, all that can be useful for our state machine and
overall stability". A plain rewrite was set aside because 364 of the 374 test files import the Python code. So no
test could check a new program, and nothing would ship until the switch. Measured, builds cost about 8 M units per
1,000 lines. The move is roughly 1 to 2 weeks of a whole week's usage, 4 to 8 weeks at a quarter.
Then (2026-10-29, evening): the fastest way, with the history of the old app not kept. (1) A Rust item ships when
cargo fmt, clippy and its tests pass on this Mac. Windows and Linux run once a day on main's head. A red system is a
log line and a dev board notification. It becomes a fix item only once `QUEUE_FIX_ITEMS` is on (the maintainer: "mac
first"). A silent one is a line. This replaces "The Rust plan's choices" 7 and 8 for each item. (2)
Python gets only the fixes you need now. A feature waits for its part in Rust. The queued features are folded
into Rust items or wait for the switch. The builds' share Python no longer uses goes to the Rust lane. (3) `prw` is
built beside the old app, not inside it. No Python caller switches to it. It has no Python fallback (`prw serve`
passing an address to Python, `prw ctl` passing a word to a script). It does not match the old words, log lines,
exit codes or JSON beyond what the page reads. It has its own empty `pr-watch.db`, and nothing is imported (the old
JSON state, logs and records stay behind). The plan shrinks from 73 items to about 30 (dev/specs/rust-migration.md).
(4) The switch is one step, with no run beside the old app first. When the Rust items are done and their tests pass
on this Mac, one install switches and the old app's LaunchAgent goes. What breaks after it is fixed forward (the
maintainer, 2026-10-30: "no 3 day side by side run, this is not production code, we are taking risks and moving fast
and forward as cheap as possible"). (5) The page and the Swift app stay for now. `prw serve`
serves the page and the JSON its addresses give. The htmx cards and the Tauri window come after the switch, for
Windows and Linux. The dev board ships first as round 3's mockup on the live read and its buttons. Its Rust chart
math, dragged panels and formatted Markdown are a second item (tools/board-window-2). The plain rewrite's cost named
above stays true. The Python tests cannot check `prw`, so each Rust item writes its own outside tests from the spec.
Nothing checks the whole before the switch. Why: the Rust lane had shipped nothing. Its one item parked on
"no answer from windows, linux, macos". The maintainer: "historical consistency is not important, what is the fastest
way to migrate to the new devboard and the new rust backend", then "yes to all five and the split".
Then (2026-10-30): the test rules' "coverage aims at 100 %" is measured, with no target. It is one end-to-end test per
item and unit tests only for the state machine and the time math ("The Rust move is ripped off like a bandaid",
badade290).
And (5)'s page stays except the setup screens and Settings. The setup item builds them as HTML and CSS with htmx
before the switch ("The first run is one screen, two when something blocks, and Settings holds the rest").
Was: one piece per item, with its Python caller switched to `prw` in the same item so the app works after every item.
The Python was the reference, with the same words and log lines. Every item was green on three systems before it
shipped. And until 2026-10-30 first `prw` ran read-only beside the old app for a few days, compared with what the
old app did (GitHub's Scientist). The switch waited for them to agree.
