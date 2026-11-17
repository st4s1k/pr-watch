---
name: a-session-that-ends-early-says-why-each-pass-works
date: 2026-10-02
section: product
state: in force
---

# A session that ends early says why; each pass works in a folder of its own.

A review session's window
stays after Claude Code ends, so its error shows the exit status and the last lines of its screen. A private
review's error never speaks of a claim or a lock. A pass in pr-watch's own clone (a private review or not) runs in a
worktree of it, one per PR, removed when its window closes. A folder of yours (repos[].folder) is used as it is.
Why: the maintainer: "check error log claim lock came off or something". A private review ended 28 s after its
start, nothing said why, and its error spoke of a claim and lock it never had. Private reviews of two PRs shared
one checkout while both windows stayed open.
