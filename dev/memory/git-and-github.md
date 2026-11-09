---
name: git-and-github
description: "Commits and repos: the private personal copy, delete only on the maintainer's word; job repos need GH_HOST set to the job host"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 537d8f00-a76e-40c0-bc9a-86c5ee164bc4
  modified: 2026-10-29T16:14:43.221Z
---

## The personal GitHub copy

Since 2026-10-15 github.com/st4s1k/pr-watch is a private copy of pr-watch with its full history (the maintainer: "make
the repo private and we'll clean up later, main thing is to keep it sync"). origin has two push addresses, the
company's and this one, so every push from the clone and its worktrees (all the runners) lands in both. Actions are on there since 2026-10-30, for the rust workflow only: its self-hosted runners are macOS and Linux (Docker) on this Mac, from `dev/setup.sh ci`; the Windows PC waits for the maintainer. Releases land there too: on 2026-10-29 both had all 985 releases, the latest with the same DMG and prw assets.
A push that failed only on github.com leaves gaps (that day: tags v1.209.3 and v1.263.4 and one tools branch);
compare `git ls-remote --tags origin` with `personal`, and `gh release list` on both, to check the sync.

**Why:** it becomes public later, made from a filtered export (WORK.md, Later, "Public copy"), never this history.
2026-10-15 the maintainer opened a second way: "consider the posibility to rewrite git history, in the future, when we
migrate to public personal repo fully, no co-authored by claude, no [the work account], only st4s1k ([the first name])".
Then: git filter-repo with a mailmap (every author and committer to the personal name and address; 2166 of 2167 commits
carry the work address) and a message callback that drops Co-Authored-By lines (486 commits on 2026-10-15, from 2026-10-05 on) and the one
"Generated with Claude Code" footer, plus the name check
over every file in every commit, since old commits still hold company words the export would have left out.

The maintainer, 2026-10-15, asked whether to strip them sooner: "with the rewrite". New commits get none since
d6afe21f (dev/state/git-hooks/commit-msg, see "Commits here carry no AI attribution lines"), so the count stops growing.

**How to apply:** a push that fails only on github.com is that copy (login, outage), not the company's. Claude may
push there itself: since 2026-10-29 `.claude/settings.local.json` allows `git push personal *` and
`run-queue.sh release-mirror`, i.e. `prw-dev run release-mirror` (the maintainer: "I want you to be able to do it"); auth is gh's github.com login over HTTPS, so
no SSH key is needed. The release mirror catches up missing tags, branches and releases at every release.
Before the copy goes public: suggest what to clean (see [[initiative]]), and Buy Me a Coffee for donations.

## No rushed deletes

Something replaced (an old skill, command, file) stays until the maintainer says to delete it. Don't schedule its deletion in a spec or plan as an automatic next step.

**Why:** the maintainer (2026-10-05), when the devboard spec planned to delete the `progress` skill once the pane worked: "yeah, let's not rush with deleting stuff".

**How to apply:** in specs and builds, write "stays; goes when the maintainer says so". Removing code that a build just added and nobody uses yet is fine. The queue's own moves are the exception: the runner deletes cut items and moves the valuable ones to later (DECISIONS, "Queued, parked, later, deleted"), and a one-off is cleaned up without asking.

Once the maintainer says delete: delete outright. No backup copies (no skill-backups/<name>-<date> folders); git
history is the backup. Check first that git holds the same content; if it does not, say so and ask.

**Why:** the maintainer (2026-10-08), on removing the open-channel skill: "yes but I don't want a ton of stale dead
backups in my system".

## The job repos are on the company's GitHub

The job repos live on the job GitHub host. gh is signed in there and on github.com, and it asks github.com by default.

**Why:** 2026-11-03 my `gh pr view` on a job repo came back "Could not resolve to a Repository". It had asked github.com.

**How to apply:** run gh for a job repo with `GH_HOST` set to the job host.

## Commits here carry no AI attribution lines

WORK.md "Commit and push" says commit messages are plain, with no Co-Authored-By or other AI lines. That rule wins
over the session's own reminder to add them. **Why:** on 2026-11-05 between 02:48 and 03:38 I pushed about a dozen
commits to main with those lines. A build agent's report named the rule. **How to apply:** in this repo, write the
message only, every commit, mine and my agents'. The commit-msg hook strips the trailer too (see checks.md); unpushed commits that slipped get their message rewritten (commit-tree, same tree).
Again on 2026-11-05. ed18977b8 at 20:08 and c3a08803a at 20:25 reached main with a "Claude-Session:" line, which
the commit-msg hook did not drop then. Since 853f02c0f the hook drops it too. A brief for a build that writes a test says
"in Rust", or the agent copies the old Python tests.

- A stacked PR's base set to main by hand drops PR Watch's link to the merged PR below it. The merged PR's old commits then go to the conflict path. Prefer letting Auto-rebase do it (2026-11-05, #139).
