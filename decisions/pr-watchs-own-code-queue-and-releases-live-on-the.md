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

Then (2026-12-11): `github.com/st4s1k/pr-watch` goes public as soon as its history is scrubbed, so app updates need no `github.com` token. The old private copy moves to a private archive, and the scrubbed `main` history and tags go to a fresh public `st4s1k/pr-watch`. Every commit's author and committer move to the personal `st4s1k` account. The `queue` branch moves to its own private repo, and stale cloud branches go. Donations, Windows CI and the new app name stay separate. Why: the maintainer, 2026-12-11, "rush the item we put off for later, to open-source the project and clean up the git history thoroughly", and answered [opensource-1], [opensource-2], [opensource-3] with the recommended picks.

Then (2026-12-17): the history was rewritten in place. The address, the dates, the order and the tags stayed the same, the commit ids did not: an id written down before that day no longer finds its commit. The releases up to v1.442.0 keep their notes and have no files any more. `bin/release.sh` runs the scan at `~/.pr-watch-dev/release-scan`, when there is one, on the files it built, and publishes nothing on a find.
