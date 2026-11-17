---
name: pr-watch-is-licensed-mit-or-apache-2-0-at-the
date: 2026-10-29
section: how-we-build
state: in force
---

# PR Watch is licensed MIT OR Apache-2.0, at the user's choice (2026-10-29).

`LICENSE-MIT` and `LICENSE-APACHE` sit
at the repo's root (the Rust way, as Tauri does). The Rust crates say `license = "MIT OR Apache-2.0"`. The public
copy and every installer carry both files. The MIT file's copyright line names the maintainer by the public handle
`st4s1k` and "the PR Watch contributors". This is because the strings check keeps the maintainer's name out of the
repo. Third-party code keeps its own license beside it (dashboard/vendor/LICENSE-*).

Why: the maintainer, 2026-10-29, "double license yeah? if so - ok", to MIT OR Apache-2.0, the Rust ecosystem's
usual pair (Apache-2.0 adds a patent grant). The repo had no license file, so its code was "all rights reserved".
