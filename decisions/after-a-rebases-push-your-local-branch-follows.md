---
name: after-a-rebases-push-your-local-branch-follows
date: 2026-10-03
section: product
state: in force
---

# After a rebase's push, your local branch follows only when it is safe.

In repos[].folder, a branch that sits at
the head that was rebased, in a clean checkout (or none), moves to the new head. The head is fetched from origin,
with git reset --keep where checked out, else update-ref. Anything else is left alone.
Why. The spec's point 5; pr-watch writes nothing else into your repos.
