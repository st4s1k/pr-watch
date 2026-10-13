# A conflict with main gets a short pass that suggests the resolution

The maintainer (2026-10-02), after "main moved after your approval" was dropped as news (item "Main moving after your
approval is no longer news") and on a pass's table that trial-merged the PR into main and showed both sides of a
conflict: "at least it assesses conflicts", then: "how about running it but only if there are conflicts, it may
comment suggestions and solutions".

Build:
- **The check is code, no Claude:** when a watched repo's main moves (the watcher reads main's head each check), for
  each open PR based on main pr-watch trial-merges its head into the new main in its own clone (`git merge-tree
  --write-tree --name-only <main> <head>`, nothing checked out, no worktree touched). No conflict: nothing happens.
- **Conflict:** an event "conflicts with main after #N merged: <files>" (the merges since the PR's base that touched
  those files, when known). For others' PRs it queues a **conflict pass**: a short session (the queue and workers of
  PR reviews, after the full reviews in line) that reads, for each conflicting file, the PR's change, main's change
  since the base, and the merge's conflict, and posts ONE PR comment: per file, what each side changed and a
  suggested resolution with a code snippet, "suggestions, the author decides" in plain words. No lock (a conflict
  already blocks the merge), no approval, no change request, no triage note; Comments only allows it, Not reviewed
  gets nothing. The comment is replaced (not added) when the set of conflicting files changes, and deleted when the
  conflict is gone.
- **Your PRs:** the same pass in private: the suggestions on the My PRs card under "Conflicts with main" (red),
  nothing on GitHub; the auto-rebase item's skip for conflicts points to it.
- Once per (PR head, set of conflicting files): main moving again with the same conflict starts nothing.
- Counts toward the daily limit; skips a PR over the size limit only if the conflicting files' diff is over it.
- Settings → Reviews: "Suggest how to resolve conflicts with main" (on by default), global and per repo / author like
  the other review settings. DECISIONS.md: the rule and the maintainer's words.
- Tests (fake gh, real git in a temp repo): no conflict → no event, no session; a conflict → one event and one queued
  conflict pass; the same conflict after another main move → nothing; a changed conflict set → the comment replaced;
  resolved → deleted; My PRs → card only; Not reviewed → nothing; the check never touches a user folder.
