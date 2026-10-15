---
name: personal-github-copy
description: github.com/st4s1k/pr-watch is a private full-history copy; origin pushes to both; Claude may not push there itself
metadata:
  type: project
---

Since 2026-10-15 github.com/st4s1k/pr-watch is a private copy of pr-watch with its full history (the maintainer: "make
the repo private and we'll clean up later, main thing is to keep it sync"). origin has two push addresses, the
company's and this one, so every push from the clone and its worktrees (all the runners) lands in both. Actions are off
there. Releases were copied once, up to v1.172.8 (2026-10-15), by a one-off script now deleted; later releases are not
copied ([[one-offs-cleaned-up]]).

**Why:** it becomes public later, made from a filtered export (WORK.md, Later, "Public copy"), never this history.
2026-10-15 the maintainer opened a second way: "consider the posibility to rewrite git history, in the future, when we
migrate to public personal repo fully, no co-authored by claude, no [the work account], only st4s1k ([the first name])".
Then: git filter-repo with a mailmap (every author and committer to the personal name and address; 2166 of 2167 commits
carry the work address) and a message callback that drops Co-Authored-By lines (486 commits on 2026-10-15, from 2026-10-05 on) and the one
"Generated with Claude Code" footer, plus the name check
over every file in every commit, since old commits still hold company words the export would have left out.

The maintainer, 2026-10-15, asked whether to strip them sooner: "with the rewrite". New commits get none since
d6afe21f (dev/git-hooks/commit-msg, [[no-coauthor-trailer]]), so the count stops growing.

**How to apply:** a push that fails only on github.com is that copy (login, outage), not the company's. Claude Code's
auto mode blocks Claude from pushing company code to the personal account as such: the maintainer runs those steps.
Before the copy goes public: [[suggest-improvements]] for what to clean, and Buy Me a Coffee for donations.
