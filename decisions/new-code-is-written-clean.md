---
name: new-code-is-written-clean
date: 2026-11-24
section: how-we-build
state: in force
---

# New code is written clean the first time; the Refactor lane cleans the old (2026-11-24).

A build writes its code to the same standard a refactor would leave: Rust best practice, no shortcut it would fix later.
"Ship first dirty, then refactor" is dropped. The Refactor lane still cleans code written before this date.
- A build brief asks for clean code, not only passing tests.
- The checks hold new code to it. A lint a refactor would fix fails the build on new lines, and old lines wait in a
  baseline that only shrinks.

Why: the maintainer, 2026-11-24: "if the codebase is quick and dirty, you're gonna be copying quick and dirty code style
before the refactoring lane has any time to fix anything". Agents copy the code around them, so dirty code spreads
faster than one lane cleans it. It replaces "we ship first dirty, then refactor" (the maintainer, 2026-11-22). "The Refactor lane
makes the code better and changes no behaviour" stays as it is.
