---
name: a-rebases-pr-comment-auto-rebase-or-rebase-now
date: 2026-10-08
section: product
state: in force
---

# A rebase's PR comment (Auto-rebase or Rebase now) says only what the PR's readers need.

What it was rebased on and
why ("Rebased on main 1a2b3c4 after #72 merged"), the new head and the old one, in plain words whether the changes
moved ("The changes are the same; only the base moved." or the files whose patches changed: "worth a second look"),
and the check only when one ran. No footer, nothing about pr-watch or its settings, no tool names. A PR built on
another says it as ticket-workflow's push note does, without the heads: "Rebased on #73 `6a8e0a4`, which is now on
main `20b8045`." or "#152 merged; rebased on main `20b8045`.", then "This PR's diff is unchanged." (the two rules
above; the maintainer, 2026-10-08: "queue 123").
Why: the maintainer: "Auto-rebase by pr-watch, for the PR's author. is a redundant line, no need for it", "just a
message about the rebase and if anything else important as well, but not the apps status and stuff", then, seeing the
footer again: "I thought we discussed not adding this kind of things".
Then (2026-11-05): the note is posted only when the rebase moved the head. A rebase that replays nothing pushes
nothing and says nothing. A PR that was just rebased is level with its base until the next check. So a review that
ends first does not rebase it again (#140 got the same note twice, "(was <same sha>)").
