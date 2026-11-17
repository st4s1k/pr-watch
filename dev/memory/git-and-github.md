---
name: git-and-github
description: "Commits and repos: the private personal copy (Claude may push), no AI trailer, delete only on the word, job repos need GH_HOST, company repo settings out of reach"
metadata:
  type: feedback
---

## The personal GitHub copy

github.com/st4s1k/pr-watch is a private copy with full history since 2026-10-15. origin has two push addresses, so every push lands in both. Actions run there for the rust workflow only (self-hosted runners from `prw-dev run setup ci`). Releases mirror there.

**Why:** it becomes public later from a filtered export (the tools queue's Later, "Public copy"), never this history. Before that, rewrite with filter-repo, mailmap to the personal name, drop Co-Authored-By and "Generated with Claude Code" lines, name check over every commit. 2026-10-15 "no co-authored by claude".

**How:** a push that fails only on github.com is that copy, not the company's. Claude may push there (`git push personal *`, `prw-dev run release-mirror`, allowed since 2026-10-29, gh's HTTPS login). Compare `git ls-remote --tags origin` with `personal` and `gh release list` on both to find gaps. Before it goes public, suggest what to clean.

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
