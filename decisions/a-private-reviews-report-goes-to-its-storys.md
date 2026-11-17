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
Why: the maintainer (2026-10-16): "issues can arise in review, so if implementation is leader, review sessions
should communicate it the issues", "and it in return communicates issues to you", "what can be automated should be
automated, AI only where strictly necessary". Then 2026-10-19, through API-4664: "it's a hierarchy", "each level in
the hierarchy should know about the rules up to the top level they answer to", "you know only down to who you can
reach ... review is out of your reach on hierarchy". The report no longer also went to pr-watch-dev.
