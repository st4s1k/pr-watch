---
name: the-code-carries-no-comments
date: 2026-11-24
section: how-we-build
state: in force
---

# The code carries no comments

No Rust file under `crates/` or `dev/` has a `//`, `///` or `//!` comment. Attributes such as `#![...]` and `#[...]` are
not comments. The reasons live in `decisions/`, in the commit message and in a clear name, never in a comment.

A code test in the `prw` crate (`code::`) fails on any comment outside a string literal. Its baseline counts them per
crate and only goes down, like the other ratchets, until it is zero.

Why: the maintainer, 2026-11-24: "don't leave comments in the code, I think the linter can be configured with that" and
"comments are for people, and this is not a library, noone will read those comments". Clippy and rustc have no lint
that forbids comments, so a test does it.

Then (2026-11-26): the last comment went, and the baseline file went with it. The test fails on any comment in a Rust
file under `crates/` or `dev/`.
