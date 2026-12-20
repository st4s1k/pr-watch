---
name: a-conflict-with-main-gets-a-short-pass-that
date: 2026-10-21
section: product
state: in force
---

# A conflict with main gets a short pass that suggests the resolution, on others' PRs; on yours a conflict session solves it; finding it is code.

When main moves, the check trial-merges each open PR on main in pr-watch's own clone
(`git merge-tree`, no Claude, never your folder). Only a conflict queues a short session, after the full reviews in
its queue, once per (PR head, set of conflicting files). It posts ONE comment (per file what each side changed and a
suggested resolution; the author decides). The comment is replaced when the files change and deleted when the
conflict is gone. For your own PRs it is on the card, nothing on GitHub. No lock, approval, change request or
triage note. Counted toward the daily limit; the size limit reads only the conflicting files' diff.
`suggest_conflicts`, on by default, global and per repo or author; Not reviewed gets nothing. The first look at a
repo only notes what conflicts. It starts when the review's pass ends. An idle question window of its PR is closed
for it.
Was: A conflict with main gets a short pass that suggests the resolution. Finding it is code.
Why. On a pass that trial-merged a PR and showed both sides, the maintainer wanted it to run only when conflicts exist. It should post suggested resolutions. On 2026-10-21 (auth #262), they approved queuing it.
Then (2026-10-27), state machine step 5 has no separate suggestion pass on your own PRs. A conflict there gets its
own conflict session, which rebases and reports, replacing both per the maintainer.
Then (2026-10-28), step 5 part 3 is built. Your PRs are still trial-merged (the files stay on the card), but none is
queued for a pass. One queued before the update is dropped when it comes due (bin/rebase/conflictpass.py).
Then (2026-11-10), a trial merge that finds a PR behind main keeps main's commit and the count behind. This holds
even when the repo's Stale main check is green. So the card names main's commit and shows Rebase now. Why. For
orders #194 it was behind main with a green Stale main, and its card had no Rebase now. The maintainer picked this
at 01:05.
