---
name: a-findings-replies-are-its-thread-one-message-in
date: 2026-10-06
section: product
state: in force
---

# A finding's replies are its thread; one message in it is a reply.

Every word on the page, the tour, the docs
and the code's own names say so. Examples are bin/thread/, bin/threadreply.py, dashboard/threadcard.py and
`pr.thread` on a card. "talk" is gone. Saved data reads as before. The files keep their names
(`<state_dir>/talk.json`, a push reading's `<pr>.talk.*`). The reason is a pass running across an update on the
version it started on (bin/jobfiles.py). It still writes talk.json at its end. A reading begun before it reads on. A
reopened window's flag is `"thread"`, and `"talk"`, as an older version wrote it, counts the same. A review window
left open across the update cannot answer (its allowed list names the scripts as they were). It closes after its
time open for questions, or with End session, and the next reply opens it again with the new names.
Why: the maintainer (2026-10-06): "is "talk" really the best professional term for what we're doing in pr watch?",
then "ok" to "thread", GitHub's own word (a review thread), and Slack's.
