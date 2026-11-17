---
name: full-test-runs-happen-in-a-frozen-copy-pr-watch
date: 2026-09-26
section: how-we-build
state: in force
---

# Full test runs happen in a frozen copy (`../pr-watch-work/test`); building goes on in `../pr-watch-work/dev`.

Why: the full run takes minutes; the build should not wait for it, and edits must not change the files under test.
