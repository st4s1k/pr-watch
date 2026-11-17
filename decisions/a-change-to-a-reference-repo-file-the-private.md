---
name: a-change-to-a-reference-repo-file-the-private
date: 2026-10-19
section: product
state: in force
---

# A change to a reference-repo file the private review read makes the review out of date, and a short pass checks only that change.

The review's session notes each file it read with `refs.py show` or `grep` and the commit
(`<state_dir>/refs-reads/<session>.json`); self-end keeps them in the record (`refsRead`). A detached process runs
after each check (`bin/selfrefs.py`, only while a PR of yours holds reads and reference repos are set). It fetches the
repos and compares. A read file that the repo's main changed since marks the review (`refsChanged`), under the repo's
own name ("architecture changed", never "the architecture"). A team's reference repo may be a shared library or an API
spec. The next check queues one short pass at the same head. It runs `refs.py diff` on the read files and asks only
whether the change contradicts the PR. Earlier findings, criteria and summary stay, and a contradiction is a new
finding. Its end moves the files to the new commit and drops the mark. A pass that reads the PR anyway (a push, Review
now) gets the same ask as one more line. A change to other files marks nothing; a commit the folder lacks (a
force-push) counts every read file as changed. Changed back: the mark goes. No reference repos: nothing is recorded,
fetched or said. Code: `bin/myprs/refschange.py`.
Why: the maintainer, 2026-10-19: "the question is when it is really ready, when there are no comments, no gaps, no
dependencies, nothing to discuss with architect, everything is green and it satisfies everything", and "by satisfies
everything I mean the latest status quo, architecture + ticket + slack + jira corrections".
