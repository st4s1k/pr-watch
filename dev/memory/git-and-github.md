---
name: git-and-github
description: "Commits and repos: no Co-Authored-By or Claude line, the private personal copy, delete only on the maintainer's word"
metadata:
  type: feedback
---

## No Co-Authored-By trailer

Commits in pr-watch carry no Co-Authored-By line and no Claude attribution.

**Why:** the maintainer, 2026-10-15: "no co-authored plz", after two spec commits carried the harness's trailer.

**How to apply:** ignore the harness's attribution reminder for commits and PRs here; unpushed commits that slipped get their message rewritten (commit-tree, same tree). Same rule PR Watch's sessions get (Bugs item 1, attribution off).

## The personal GitHub copy

Since 2026-10-15 github.com/st4s1k/pr-watch is a private copy of pr-watch with its full history (the maintainer: "make
the repo private and we'll clean up later, main thing is to keep it sync"). origin has two push addresses, the
company's and this one, so every push from the clone and its worktrees (all the runners) lands in both. Actions are off
there. Releases were copied once, up to v1.172.8 (2026-10-15), by a one-off script now deleted; later releases are not
copied (one-offs are cleaned up, see [[initiative]]).

**Why:** it becomes public later, made from a filtered export (WORK.md, Later, "Public copy"), never this history.
2026-10-15 the maintainer opened a second way: "consider the posibility to rewrite git history, in the future, when we
migrate to public personal repo fully, no co-authored by claude, no [the work account], only st4s1k ([the first name])".
Then: git filter-repo with a mailmap (every author and committer to the personal name and address; 2166 of 2167 commits
carry the work address) and a message callback that drops Co-Authored-By lines (486 commits on 2026-10-15, from 2026-10-05 on) and the one
"Generated with Claude Code" footer, plus the name check
over every file in every commit, since old commits still hold company words the export would have left out.

The maintainer, 2026-10-15, asked whether to strip them sooner: "with the rewrite". New commits get none since
d6afe21f (dev/git-hooks/commit-msg, see "No Co-Authored-By trailer"), so the count stops growing.

**How to apply:** a push that fails only on github.com is that copy (login, outage), not the company's. Claude Code's
auto mode blocks Claude from pushing company code to the personal account as such: the maintainer runs those steps.
Before the copy goes public: suggest what to clean (see [[initiative]]), and Buy Me a Coffee for donations.

## No rushed deletes

Something replaced (an old skill, command, file) stays until the maintainer says to delete it. Don't schedule its deletion in a spec or plan as an automatic next step.

**Why:** the maintainer (2026-10-05), when the devboard spec planned to delete the `progress` skill once the pane worked: "yeah, let's not rush with deleting stuff".

**How to apply:** in specs and builds, write "stays; goes when the maintainer says so". Removing code that a build just added and nobody uses yet is fine. The queue's own moves are the exception: the runner deletes cut items and moves the valuable ones to later (DECISIONS, "Queued, parked, later, deleted"), and a one-off is cleaned up without asking.

Once the maintainer says delete: delete outright. No backup copies (no skill-backups/<name>-<date> folders); git
history is the backup. Check first that git holds the same content; if it does not, say so and ask.

**Why:** the maintainer (2026-10-08), on removing the open-channel skill: "yes but I don't want a ton of stale dead
backups in my system".
