---
name: a-push-the-review-answering-your-session-reads
date: 2026-11-12
section: product
state: in force
---

# A push the review answering your session reads counts as that head's review.

The review answering your session
reads a push it announces (`threadread.py start`, in its window). It writes its findings as a private review does and
records them (`threadread.py end`), fixed, new and still open. The private review queued for that head leaves the
queue ("already read by the review answering your session"). Its start and findings files are its own (`<pr>.talk.*`),
so a private review of the PR never deletes its draft. While it reads (a pass's time limit at most, and only while its
session runs in its window), no private review of the PR starts. Review now says why. It records only a head not
reviewed yet. It never records while a private review of the PR runs. It never records over a review that moved
meanwhile (a newer one, a rebase that carried it). Stopped before its end, it records nothing and the queued review
runs.
Why: asked with the rule above and left out of it, since both sides shared the PR's start and findings files. Each
push the channel's review had read got a second private review of the same head. This is the token cost the maintainer
keeps asking to cut ("be more conservative on the token usage").
Then (2026-11-12 11:39): the Rust app gets this rule again, at the push. With Private review on, a staged fix to a
review's finding waits for a pass that reads it. When the tree the push sends is the tree that pass read, the push
marks the new head reviewed. It sends each pushed finding the read did not name again to Done. A pushed tree that
differs still gets its pass, and so does a push no pass read while staged. Why: the read was not carried over the
push, so each fix round got a second review session for the same change. A rebase that changed no patch already
carries its read. The cost comes from the code and was not measured. The maintainer, 11:39: "workflow-duplications -
your picks", on [workflow-duplications-1]. Not built yet: the queued app item `push-carries-read` (topic
workflow-duplications).
