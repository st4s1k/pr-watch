---
name: a-private-reviews-report-goes-to-its-storys
date: 2026-10-16
section: how-we-build
state: in force
---

# A private review's report goes to its story's session only.

A report a private review files (its window's record
says private; a reopened one too) goes in one line. The line comes from a fixed template (`devtell.reported()`) and
goes to the PR's story's session (`ticketsession.above()`): "<KEY> review of #<n> reported: <its text> (record <id>)".
In the automatic flow that is the story's implementing session, not the PR's fix session. The messenger
sends it in a process of its own (`bin/reporttell.py`, on the host's report.filed point), so the review's
command does not wait. Any other report, and one on a PR whose story has no session, stays a record
only. Nothing further up gets it. The story's session passes on what is PR Watch's, by the way your
instructions say.
Why: on 2026-10-16, the maintainer asked review sessions to report issues up to the implementing session and then to you. They kept automation everywhere except where AI is needed. On 2026-10-19, through API-8071, they noted that each level in the hierarchy answers only to the level directly above it. The report no longer also went to pr-watch-dev.
