---
name: a-part-of-an-item-builds-and-reviews-at-its-own
date: 2026-12-01
section: how-we-build
state: in force
---

# An item built in parts is built in one session and reviewed once, at the item's size

One build session writes all the parts not yet built, in order, one commit per part, each with its tests. It compiles
and tests once after the last part, fixes what fails and checks again. It looks names, types and signatures up with the
LSP tool, not with the compiler. The item then goes through its checks and one review over all its commits, its fixes
and its ship, and leaves the queue. A session that ends early (context or time) after some parts writes the item's text
with a "Part N built" line for each part built and ends READY with its last commit: the item stays queued, and the next
build goes on at the first unbuilt part.

Plan, build, review and fix run at the item's size, the second review one size down (see "The second review round runs one size down, never below M"), whatever size the plan's part headings say. The
plan's part sizes stay only for the devboard's Parts list. The lane's cost sum counts a waiting split item once: one
build and one review at the item's size.
Why: the maintainer, 2026-12-01: the reviews cost more than the builds. Part 1 of `session-stop-resume` was a 0.21 M
build, and a review averages 0.3 M with half of them adding a fix and a second review, so five parts meant five review
rounds. "Write it all, with tests, check only once, fix failures, check again."
This replaces the rule of the same day that built and reviewed each part at its own size ("parts should use models
appropriate to individual part size"): a part is no longer a build of its own.

Then (2026-12-10, topic item-tokens): a fix after review resumes the item's build session instead of starting fresh. A plan pre-packs its named file ranges into the build prompt. Single-commit M items skip the separate plan and review sessions, while L, XL and multi-part M items keep both. Why: sessions used 468 million tokens in half a day, with builds rereading 60 % of planned files and cold-starting fixes. The maintainer picked this in quiz [speed-2] without weakening any model.
