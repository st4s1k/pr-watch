---
name: test-programs-start-without-macoss-first-start
date: 2026-11-02
section: how-we-build
state: in force
---

# Test programs start without macOS's first-start check: the Rust tests are one program, and a developer's terminal is listed under Developer Tools (2026-11-02).

crates/prw/tests is one test program (tests/testsuite/), and a test
refuses any other top-level file there. A developer adds their terminal under System Settings › Privacy & Security ›
Developer Tools. No script can do it, so `dev/setup.sh` times a freshly built small program. The script prints one
line saying where to add the terminal when the program's first start takes over a second (item
setup-checks-developer-tools). Why: on 2026-11-02 each Rust ship compiled in 2.5 min, then waited about an hour while
macOS checked 82 new test programs. Test runs timed out at launch. After the maintainer added Ghostty a new program
started in 0.13 s (nextest docs, nexte.st/docs/installation/macos/). The maintainer, 2026-11-02: "yes".
