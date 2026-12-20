---
name: a-test-that-fails-on-main-too-still-holds-an-item
date: 2026-10-30
section: how-we-build
state: in force
---

# A test that fails on main too still holds an item that adds a failure of its own (2026-10-30).

The runner compares
the failure lines of the item's run and main's (each failing test and subtest, each entry an assertion lists). A line
only the item has holds it and is named. The same lines do not hold it. No test to run is said and skipped, never
called a failure. Main is made green first (Rust item architecture-test-green, VIP). Why: main failed
test_architecture from 12:34 that day. The rule "fails on main too, not held against it" let new breaks in unseen
(team ticket keys in Rust code at 22:01). The maintainer's quiz picked cleaning main first and holding new breaks.
