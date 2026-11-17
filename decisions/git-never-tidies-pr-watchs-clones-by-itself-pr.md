---
name: git-never-tidies-pr-watchs-clones-by-itself-pr
date: 2026-10-12
section: product
state: in force
---

# git never tidies PR Watch's clones by itself; PR Watch tidies one only when nothing uses it.

Each clone PR Watch
keeps has `gc.auto 0` and `maintenance.auto false`. When a review starts, PR Watch runs `git gc --auto` in that
clone. It runs only if no review window of the repo is open and no Auto-fix or ticket session, rebase or other check
uses it. A
finished pass's open window holds it too, because it may still answer your session. Why: a pass's `git log -S`
fetched each old file as it read it. One fetch started git's tidy-up, which packed the clone under the search, and
the next fetch failed (2026-10-12).
