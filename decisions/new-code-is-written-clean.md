---
name: new-code-is-written-clean
date: 2026-11-24
section: how-we-build
state: in force
---

# New code is written clean the first time, never copies faulty patterns, and rewrites bad code instead of patching it (2026-12-24).

A build writes its code to the same standard a refactor would leave, using Rust best practice and no shortcut it would fix later.
"Ship first dirty, then refactor" is dropped. The Refactor lane still cleans code written before this date.
- A build brief asks for clean code, not only passing tests.
- The checks hold new code to it. A lint a refactor would fix fails the build on new lines, and old lines wait in a
  baseline that only shrinks.

Why: on 2026-11-24, the maintainer noted that quick and dirty code causes agents to copy that style before refactoring runs. Agents copy the code around them, so dirty code spreads
faster than one lane cleans it. It replaces shipping dirty first and refactoring later (the maintainer, 2026-11-22). "The Refactor lane
makes the code better and changes no behaviour" stays as it is.

Then (2026-11-30): the lint tables are in the root `Cargo.toml`, the devboard's and the ticket board's. Clippy's
`pedantic` group is on, with eight noise lints off. Unwrap and expect are allowed in tests only. `nursery` stays off,
because its lints are unfinished. Why: the maintainer confirmed the item on 2026-11-30. Clippy does not see a helper
in an integration test as a test. So the gate does not count unwrap and expect in a file under a `tests/` folder.

Then (2026-12-24). Existing code is not proof a pattern is good. Never copy a shortcut or broken pattern from nearby code. When old code is badly built, rewrite the module cleanly instead of patching around it. Check that the rewrite keeps every working behaviour and edge case. Handle every `Result`, `Option`, error path, and state branch explicitly. Never drop errors with silent `let _` or bare `.ok()` calls. Never add crutches or caller-side workarounds. Cover every new branch, error path, and edge case with a test that fails first. Why. On 2026-12-24, the maintainer asked to stop AI sessions from copying faulty neighbor patterns or patching bad code. They explicitly allowed large rewrites to keep code quality high. Was. New code is written clean the first time; the Refactor lane cleans the old (2026-11-24).
