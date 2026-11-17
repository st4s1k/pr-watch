---
name: a-session-pr-watch-starts-on-an-enterprise-repo
date: 2026-10-15
section: how-we-build
state: in force
---

# A session PR Watch starts on an Enterprise repo has `GH_HOST` set to that repo's host; one on github.com has none.

Every bare `gh api repos/…` of a skill then reaches the PR's own host (core/sessionenv.py `pairs()`).
Why: 2026-10-15, a pass's reply on an Enterprise PR failed with 404 because gh went to github.com, its default.
