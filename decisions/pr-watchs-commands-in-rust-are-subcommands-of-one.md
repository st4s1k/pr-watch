---
name: pr-watchs-commands-in-rust-are-subcommands-of-one
date: 2026-10-19
section: how-we-build
state: in force
---

# PR Watch's commands in Rust are subcommands of two binaries: `prw` for reviews, `dlvr` for the rest (2026-12-01).

The source is `crates/` (one cargo workspace; it was `rust/` until 2026-11-06, crate `prw`); `prw
libfile <path> [<entry>]` is the first and replaced `bin/jarentry.py`. The binary is `bin/prw` (built, never tracked).
The app's build puts one signed file for both CPUs in it. A checkout builds it with cargo, or downloads the release's
`prw-<tag>` (SHA-256 checked) in `./install.sh`. `libfile` reads a file only inside six caches (Maven's and Gradle's
jars and `.pom` files, this checkout's `node_modules` and `.venv/lib`, Go's and Cargo's). It goes by real path, so no link or `..`
leaves them. "This checkout" is the nearest folder up from the working directory that holds `.git`. This does not
reopen "PR Watch stays Python". The trial measures, the maintainer decides.
Was: PR Watch's commands in Rust are subcommands of one binary, `prw` (trial, 2026-10-19).
Was (until 2026-12-01): one binary `prw` held every part.
Why: on 2026-10-19, the maintainer approved a trial after asking for PR Watch to assume only Git, GitHub, Jira and the tools it runs on. A Maven-only jar reader gave a Gradle, npm, Go or Python repo nothing.
Then (2026-10-29): the trial ends in Rust's favour. Every piece PR Watch moves out of Python becomes a `prw`
subcommand ("PR Watch moves to Rust one piece at a time").
Then (2026-12-01): two binaries, built from the one workspace. `prw` is the review tool. `dlvr` is today's `prw`
renamed, with My PRs and My tickets ("Two tools, kept apart in the code"). `libfile` and the other shared words stay in
both where a session needs them.
