---
name: a-fix-that-is-no-commit-is-done-without-a-push-and
date: 2026-10-26
section: how-we-build
state: in force
---

# A fix that is no commit is done without a push, and its session is told once to apply it.

This holds when every
finding is settled. The diff your session sent for the review's read names only files that exist on this Mac outside
the repo. An example is a description it wrote in its scratchpad. No push can carry it. The findings fixed locally
become `done` (the same step a carrying push takes, `localreview.mark_done()`). The read goes. The session is told
"Nothing to push:
apply the new description on GitHub yourself and post your replies with `<command>`" (`bin/fixpush/nopush.py`). A
path of the repo, a diff read in a checkout, a comment's or a handed change's fix keep waiting for their push.
PR Watch writes nothing to GitHub. Why: on 2026-10-26, the maintainer asked whether it had stalled because storage #201 sat in Pushing · "Fixes not pushed" for 80 minutes over a description-only fix.
