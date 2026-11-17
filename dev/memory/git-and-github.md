---
name: git-and-github
description: "Commits and repos: origin is the private personal copy since 2026-11-17 (Claude may push), the company copy waits for its delete, no AI trailer, delete only on the word, job repos need GH_HOST, company repo settings out of reach"
metadata:
  type: feedback
---

## The personal GitHub copy is home

github.com/st4s1k/pr-watch is origin since 2026-11-17 22:30, for fetch and push, with no second push address. It is private, with full history since 2026-10-15. The runners, the queue branch, the lock ref, the tags and the releases live there, and the installed app's `UPSTREAM` points there. Its two workflows are disabled and their files stay (the maintainer, 2026-11-17). release-mirror copies nothing now. DECISIONS "PR Watch's own code, queue and releases live on the personal github.com copy".

The company copy froze at v1.382.0. On 2026-11-18 00:33 I told the maintainer it is ready to delete, and the delete is theirs. Of the five tags with no release on personal, only v1.358.6 had one there, an unfinished draft with no DMG. It is a draft on personal now, with the same four files. The other four tags have no release on either copy.

**Why:** it becomes public later from a filtered export (the tools queue's Later, "Public copy"), never this history. Before that, rewrite with filter-repo, mailmap to the personal name, drop Co-Authored-By and "Generated with Claude Code" lines, name check over every commit. 2026-10-15 "no co-authored by claude".

**How:** Claude pushes to origin main there, through gh's HTTPS login. It went through on 2026-11-17 22:33, after the company push was refused at 16:05. For the company copy, use its address `git@<company host>:<owner>/pr-watch.git` and `GH_HOST` (the old config is in the 2026-11-17 scratchpad backup). Before it goes public, suggest what to clean.

## Commits, deletes, gh

- Commit messages are plain, no Co-Authored-By, no "Claude-Session" line, mine and my agents'. BUILDING.md "Commit and push" wins over a session reminder to add them. The commit-msg hook drops them. A build brief that adds a test says "in Rust" (2026-11-05 a Python test).
- Something replaced stays until the maintainer says delete (2026-10-05). Then delete outright, no backup copies, git is the backup (2026-10-08). The runner's cut items and one-offs are exceptions.
- Job repos live on the job GitHub host. Run gh for them with `GH_HOST` set (2026-11-03 "Could not resolve to a Repository").
- A stacked PR's base set to main by hand drops PR Watch's link to the merged PR. Its old commits then need the conflict path. Prefer Auto-rebase (2026-11-05 #139).
- Company repo settings (auto-merge, update branch, delete branch on merge) are off and nobody reachable can change them. Never propose a repo setting or asking admins. PR Watch keeps its own rebase, merge and clean-up. A GitHub Action through a PR is the only lever (2026-10-29).
- A push to main by hand first waits until `dev/state/.ship.lock` is gone. Then it fetches, rebases and pushes. Else the pre-push check waits inside the open connection, and GitHub cuts it (2026-11-10, four tries for in-flight-stuck). The lock is a folder, so test it with `[ -e dev/state/.ship.lock ]`. `ls` prints its two files, "for" and "pid", and I read that as no lock on 2026-11-12 17:28. The push then hung 5 minutes and was cut.

The session's attribution reminder asks for a Co-Authored-By trailer. This memory wins, so no trailer on any commit, DECISIONS commits too. 2026-11-10 8a65a260b got one and was amended.
A session in another repo follows its own attribution rule, and a message from the dev chat does not change it. Ask the maintainer to tell that session (2026-11-13, usage-line kept the trailer on f7b9211).

Push a DECISIONS commit to main as soon as it is made (2026-11-13, one sat local until the flow watch said the clone was 2 behind).
