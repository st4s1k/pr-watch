---
name: a-pass-never-starts-for-a-head-already-reviewed
date: 2026-09-30
section: product
state: in force
---

# A pass never starts for a head already reviewed with nothing new since.

The watcher reads the PR's mark
again just before it reports an event. A background pass checks the PR again just before it starts. One
already reviewed leaves the line with one line in the actions log. Review now is the exception. It is a full
review, as its rule above says.
Why: the maintainer: "why are we reviewing again? did the checksum of the branch change?". A check that read the
marks just before a pass saved its own reported the push again. A second pass approved the same head.
