---
name: rust-tests-run-under-nextest-everywhere
date: 2026-11-05
section: how-we-build
state: in force
---

# Rust tests run under nextest everywhere (2026-11-05).

Builders, agents and the devboard's check run `cargo nextest run`
plus `cargo test --doc` (nextest skips doctests), as the runner's check does. So a pass by hand is a pass in the
check, with the same limits and output. The maintainer's quiz pick, "nextest everywhere". The devboard has its own small
`dev/board-window/.config/nextest.toml`, with no setup scripts.

Then (2026-12-06): the board's suite gets a setup script that builds the day fixture once per run; the item is queued in tools (topic slow-checks).
