---
name: each-review-queue-pr-reviews-my-prs-has-its-own
date: 2026-10-08
section: product
state: in force
---

# Each review queue (PR reviews, My PRs) has its own number of workers, 1 to 8, default 1. A worker is one PR's whole review flow.

Set on the Review queue's head (a ring with the number, one arc per worker, blue busy, grey free, "workers · N busy").
The buttons are ▲ ▼ as bare symbols, greyed at an end with a hover saying why. It is also set in Settings, then
Reviews (`auto_review.at_once.prs`, `.mine`).
Each queue starts its next PR while it has a free slot. Neither waits for the other, and within a queue the order
stays. A pass in pr-watch's clone works in a worktree of its own. A folder of yours (repos[].folder) takes one pass at
a time. A lower number stops nothing that runs. A higher number asks first, in the page's dialog, as an action ("Add
another PR-review worker?", "5 reviews would run at the same time, each using your Claude usage.", Cancel focused /
"Add a worker"). After a yes a raise stays quiet for 1 day, then 1 week, then 4 weeks (each later yes 4 weeks). This
is kept in the state folder. Past 4 it asks every time, also in that quiet time. It says what each review of that
queue took on this Mac, the average peak memory of its last 10 passes. The memory is sampled at each turn of the
sessions, kept in sessions.log with their end ("not known yet" with fewer than 3). A lower number never asks.
Why: the maintainer: "I want to manage queues as well, just like horizontal scaling with pods, I want to choose how
many agents work at the same time for given jobs, like PR reviews and My PRs"; then "need a pop-up warning as well,
that increasing the number may increase session usage, after the number is set and user acknowledged, need a backoff
timer that won't show this warning again, but only for increasing". The look: "a big number and arrows up/down like
OpenShift pod number configuration near the title of the queue (up/down) N workers" (picked A of
`~/.pr-watch-dev/mockups/specs/workers-accepted.png`), "just the symbol bigger no need for the shape in the background". It replaces "your PRs
only after every pass on other people's PRs" ("I don't want my PR to block PR reviews by making them wait their
turn"). Up to 8 workers. The maintainer: "also why is max workers 4?" (no reason was written down; 4 was a cautious
cap), then "want that" to 8, with what each extra one costs above 4, and "question should sound like 'Add an extra
worker'". The look is `~/.pr-watch-dev/mockups/specs/workers8-accepted.png`, "lgtm". The cost is memory only, no share of the plan's 5-hour
window. The maintainer, 2026-10-08: "we never exhaust the 5h window, I don't see a point in monitoring it".
Then (2026-11-03): a worker is one PR in flight. Its review, fix, conflict and check sessions all count as that one
worker. The PR gives its worker back when none of its sessions works, so an idle review open for questions holds none.
No other limit holds a session, since the maintainer watches the numbers. A review that waits says "Waits for a free
worker". Was: a worker was one session at once. The Rust app also held every start under a hidden limit of 4 live
sessions of any kind. Why: that day auth #282 waited 48 minutes under "4 workers · 0 busy". Idle finished reviews, a
fix session and a plan session filled the hidden 4, so raising the workers could not help. Item:
rust-review-queue-places.
