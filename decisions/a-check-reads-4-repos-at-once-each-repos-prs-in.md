---
name: a-check-reads-4-repos-at-once-each-repos-prs-in
date: 2026-10-20
section: how-we-build
state: in force
---

# A check reads 12 repos at once, each repo's PRs in one query, and times every call.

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
Why: on 2026-10-20, the maintainer asked to run calls in parallel to save time and queued the change. The check read 9 repos one after another in 81 s with about 110 calls. They also asked to make each repo an inline expandable row showing every segment instead of adding another fold under it. They approved the full-panel mockup.

Then (2026-12-18): the Rust query has the review threads in it, 20 asked per PR. A PR with more is read again in the
same check with 100, one query for all such PRs of the repo; a failed second read fails the repo's read as a failed
batch does. A test counts the points of the query text by GitHub's formula (10 PRs at most 6; 100 threads cost 21,
20 cost 5). Why: at 100 a day's checks passed the 5,000 points an hour. The dev chat added this; it is the topic
github-calls-of-a-quiet-check.

Then (2026-12-19): 12 repos at once, the maintainer's yes; est. 4 to 6 s off every check; up to 13 calls reach GitHub in the same second.
Measured on v1.448.0 the same night: reading GitHub took 7.4 s, not 9.4 s, which is 2 s off and not 4 to 6. With 13 queries
at once the company's server answered each in 5.1 s, against 2.5 s with 4 at once. More queries at once cut little
more: smaller queries are the next lever.

Then (2026-12-20): each known repo starts with one light alias probe query. A full PR query runs only for PRs whose
probe changed, or that are new, gone or unsure. The check panel keeps one row per repo. Why: on v1.448.0 a quiet
check spent 7.18 s reading GitHub, and 10 of 64 rounds hit the 8 s repo limit. The dev chat picked option B1 in
topic quiet-round-github-read.

Then (2026-12-21): after a probe that answered, the repo's follow-up reads get their own time: 8 s, or 14 s minus
the probe's time when that is less, never under 4 s. A repo's whole read stays under about 14 s. Each follow-up read
stands alone: PRs whose read failed keep their cards and wait for the next check, and the rest are kept. The repo
fails only when no follow-up read answered. A probe that times out keeps the repo warm; one whose answer cannot be
used still makes the next check read it cold. Why: on v1.454.0, 342 of 4,511 repo reads hit the 8 s limit, 278 of
462 failed calls were follow-ups left with what the probe had not used, and the slowest repo failed 16 checks in a
row. The queue item a-slow-repo-keeps-what-it-read.

Then (2026-12-21): a PR whose probe moved only in mergeable or merge state is not read in full. Its card takes
both from the probe. An unsure card is still read in full at the next check. Why: when main moves, GitHub answers
UNKNOWN on both for every open PR on it, then the old answers again. So each push read every open PR in full twice.
On v1.454.0, the slowest repo had 24 open PRs, all UNKNOWN at the first probe after a push. The next probe gave the
same answers as before. The queue item e-pr-sign-base-move.
