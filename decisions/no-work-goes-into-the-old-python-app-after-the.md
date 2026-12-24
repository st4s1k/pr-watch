---
name: no-work-goes-into-the-old-python-app-after-the
date: 2026-11-02
section: how-we-build
state: retired
---

# (Retired 2026-12-22) No work goes into the old Python app after the switch (2026-11-02).

App and bug items build in Rust, in the Rust
lane. The app runner and the bug runner rest, and the tests job and the tests runner are paused. One item
(python-goes) deletes the old app's Python, its tests and `skills/`, as the Rust plan (in git's history until 2026-12-22) says for after the
switch. It waits for every item that reads the Python as its reference. The two features that shipped only into Python
that day are ported (rust-question-round-and-accept). A queued item that asks for the old look of a page the decisions
redrew is built to the decided look. The item rust-settings-look-as-before (v1.272.0's Settings) is folded into
rust-parity-settings-screen with "The first run is one screen ... Settings holds the rest". Why: since the switch two
features went only into Python and never reached the app (a9f6953ad, 847f4b2dc). The shipped pr-implement skill runs
`prw ask` with `--recommended`, which Rust joins into one question. Also, 19 Python test fixes shipped, and the tests
job ran 3,160 Python tests after each release (89 min). On 2026-11-02, the maintainer approved all three steps. The first is
to port both to Rust and send app and bug work to the Rust lane. The second is to pause the tests job and the tests
runner and queue "The Python goes". The third is to fold the two Settings items into the decided layout.
Then (2026-11-08): the port and the Python are gone, so app and bug work builds in the app and bugs lanes again, in
Rust. See "The Refactor lane makes the code better and changes no behaviour".

Retired (2026-12-22): the old Python app. The rules now are "The old Python app is gone" and "The Refactor lane makes the code better and changes no behaviour".
