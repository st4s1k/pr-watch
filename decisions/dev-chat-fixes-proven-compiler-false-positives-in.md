---
name: dev-chat-fixes-proven-compiler-false-positives-in
date: 2026-12-26
section: how-we-build
state: in force
---

# Dev chat fixes proven compiler false positives in the release scan without asking (2026-12-26).

When the release file scan stops on proven compiler or binary noise, the dev chat fixes it directly. Back up the scanner script, update the rule, test that real leaks are still caught, and start the release again. Report the result in one plain line. Any hit in real text, docs, file names, emails, or secrets still stops the release and waits for the maintainer.

Why: on 2026-12-26, asking the maintainer to judge low-level parser rules for random Rust hashes slowed releases without adding safety. The dev chat knows the scanner code better.

Downside: a bad scanner edit could widen a filter without a second check. The backup copy and mandatory real-leak tests limit that risk.
