---
name: every-lanes-done-holds-what-it-finished-until-mark
date: 2026-10-30
section: how-we-build
state: in force
---

# Every lane's Done holds what it finished until Mark all seen, and nothing else clears it (2026-10-30).

Features,
Bugs, Tests, Tools and Rust show the same sections from the same code. They are the item in flight, Queue, Done,
Parked and Later, each shown only while it has something. Done lists every item and part the lane finished since its
last Mark all seen (every one when never pressed). It is read one way for all five, with no cut at midnight and none
for the log's size. An app lane's item shows once a release carried it live. Why: the maintainer noticed the tools queue lacked a Done section and asked for all queues to share common components with Done never cleared automatically. Tools' Done had been empty since 10-25
and its read named the branch as a pattern git takes for `queue/*` (tools item done-for-every-lane).
