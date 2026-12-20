---
name: test-programs-start-without-macoss-first-start
date: 2026-11-02
section: how-we-build
state: in force
---

# Test programs start without macOS's first-start check: the Rust tests are one program, and a developer's terminal is listed under Developer Tools (2026-11-02).

Each app crate builds its integration tests as one program, and a guard test refuses any stray file there. A developer adds their terminal under System Settings › Privacy & Security ›
Developer Tools. No script can do it, so `dev/setup.sh` times a freshly built small program. The script prints one
line saying where to add the terminal when the program's first start takes over a second (item
setup-checks-developer-tools). Why: on 2026-11-02 each Rust ship compiled in 2.5 min, then waited about an hour while
macOS checked 82 new test programs. Test runs timed out at launch. After the maintainer added Ghostty a new program
started in 0.13 s (nextest docs, nexte.st/docs/installation/macos/). On 2026-11-02, the maintainer approved it.

Then (2026-12-06) merging `crates/window/tests`, `crates/ui/tests`, and `crates/features/writing/tests` into `tests/all.rs` cut workspace test binaries from 118 to 35. The test count stayed equal at 4937 before the new guard test and 4938 after it, with 2 ignored. Clean `cargo nextest run --no-run` fell from 168 s to 139 s for the workspace. `prw-window` fell from 88 s to 34.4 s, `prw-ui` from 23.7 s to 18.4 s, and `prw-window` with `dev` from 59.4 s to 20.2 s. On this Mac with Developer Tools enabled, a fresh binary started in 5.9 ms first and 5.1 ms second, a 0.8 ms gap.
