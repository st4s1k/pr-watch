---
name: a-check-reads-4-repos-at-once-each-repos-prs-in
date: 2026-10-20
section: how-we-build
state: in force
---

# A check reads 4 repos at once, each repo's PRs in one query, and times every call.

The watcher reads
`REPOS_AT_ONCE` = 4 repos side by side (a constant, no setting; `bin/reporead.py`). Each repo's look and cards run on
one thread. Its events, health and cards' file run on the main thread in the repos' order. A repo's PRs' reviews,
conversation and checks are one GraphQL query for ten PRs (`bin/prbatch.py`), in the shape the REST reads gave. The
cards take the look's reviews and checks. Not in it are the review threads (asked where a mark needs them) and each
review's inline comments. A connection under each of 100 reviews or threads makes a query cost a hundred times more
of the GraphQL limit, which every check spends. A query GitHub refuses (its own rate limit) falls back to the
PR-by-PR reads. One that cannot reach the host fails the look, as any network failure. Every gh call is named and
timed (`core/callnames.py`, `core/github.py`) into the check's steps. The panel's Read GitHub step draws a row per
repo on one time scale, each opening to its calls and PRs. It replaces the "each PR" fold. `dashboard_bytes` rose by
9.8 KB for it. A repo is slow when it took twice the others' median and 3 s more; a retried call is slow.
Why: the maintainer, 2026-10-20: "can it be parallel calls to save time?" then "yes, queue it". The check read 9
repos one after another in 81 s with about 110 calls; "why not make each repo a potential spoiler instead of adding
a new
spoiler under it", "show inline and the open spoiler view, to analyze each segment" and "yes" to the full-panel
picture.
