---
name: a-part-stopped-in-its-fix-goes-on-from-its-commit
date: 2026-11-26
section: how-we-build
state: in force
---

# A part stopped in its review's fix goes on from its built commit (2026-11-26).

A review's fix session can be stopped or cut off, and a runner can die during a review or a fix. From the built
commit until the reviews end, the runner keeps `<slug>.kept` beside the plan. It holds the part's number, the
review's round, its finds and that commit. The next start of that part cherry-picks the commit, fixes the finds left and runs the
reviews left. It does not plan or build the part again.

The kept file is emptied when the reviews end. A commit that is gone from the repo is planned and built as before.

Why: on 2026-11-24 part 4 of "The window draws every frame fast" was built and reviewed twice. A STOP at 16:04 dropped
`afab085d9`, and the part was planned and built again.
