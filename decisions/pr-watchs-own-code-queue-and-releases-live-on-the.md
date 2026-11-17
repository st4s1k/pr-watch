---
name: pr-watchs-own-code-queue-and-releases-live-on-the
date: 2026-11-17
section: how-we-build
state: in force
---

# PR Watch's own code, queue and releases live on the personal github.com copy, and the job host keeps only the job work (2026-11-17).

origin is github.com/st4s1k/pr-watch for fetch and push, with no second push address. The clone and its worktrees
share that one setting, so every runner fetches, locks and pushes there. The queue branch, the lock ref, the tags and
the releases live there. `bin/release.sh` publishes on origin's host and writes that host into the app's `UPSTREAM`. So
an installed app looks for its updates there, through gh's github.com login, since the repo is private. The app's job
work stays on the job host, set by the presets, `github_host` and `GH_HOST`. The copy's GitHub Actions workflows stay as
files and are disabled. The company copy froze at v1.382.0, and the maintainer deleted it on 2026-11-18. The one
release that github.com lacked, the unfinished draft of v1.358.6, is a draft there now.

Why: on 2026-11-17 the maintainer asked to move everything there, the releases and the app's updates too. That evening
the company host did not answer from this Mac from 21:52, and every runner stalled on its fetch and its lock read.
