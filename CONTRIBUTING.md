# Contributing to PR Watch

Thank you for helping improve PR Watch.
Read [Development](docs/development/README.md) for the project layout and test commands.

## Prerequisites

Install the Rust toolchain and `cargo-nextest` before you build or run tests.

## Build and test

Run these commands from the repository root.

1. Build the workspace.

```bash
cargo build
```

2. Format the code and check for warnings.

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
```

3. Run the test suite and doc tests.

```bash
cargo nextest run
cargo test --doc
```

## Code and writing rules

Keep each change small, modular, and covered by unit tests.
Do not add comments to Rust files under `crates/`.

Follow the writing standard in [prw-writing-std](skills-prw/prw-writing-std/SKILL.md) for docs, release notes, and screen text.
Check new prose with `cargo run -p ticket-workflow -- writing check <file>` before you open a pull request.

## Pull requests

1. Open an issue first for large features or design changes.
2. Create a branch from `main` for each change.
3. Update `CHANGELOG.md` under `## Unreleased` if your change affects users.
4. Fill in the pull request checklist and wait for CI checks to pass.
