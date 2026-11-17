---
name: pr-watch-hides-its-own-older-notes-on-your-prs-as
date: 2026-11-05
section: product
state: in force
---

# PR Watch hides its own older notes on your PRs as outdated (2026-11-05).

A note of PR Watch's kinds carries a
hidden marker line. The rebase note (PR Watch's and your ticket sessions') has `<!-- pr-watch:rebase -->`. The
progress and lock notes your sessions post have `<!-- pr-watch:progress -->` and `<!-- pr-watch:lock -->`. At each
check, on each open PR of yours, every marked comment by your login except the newest of its kind is minimized as
outdated. One already minimized is skipped. When the PR merges, all its marked comments go, whether the check sees the
merge or PR Watch merges it. Rebase notes from before the marker are matched by their exact start ("Rebased on ",
"Rebased onto ", "#<n> merged; rebased on main"). A comment with no marker is never hidden, such as a fix note, a
reply to a finding, anything a person wrote. The check's one read of the PR's comments serves it; a merge by PR Watch
reads them once. The ticket-workflow skill puts the marker in its rebase note.
This fits the rule above (no footer on the rebase note). The marker is a hidden line that shows nothing, not a footer,
and says nothing about PR Watch to a reader.
Why: the maintainer (carried by the topic session, 2026-11-05 12:10): "prw should hide the old progress/lock messages
as outdate too, after making those changes, notify pr-watch-dev". Seven rebase notes on #140 had been hidden by hand.
